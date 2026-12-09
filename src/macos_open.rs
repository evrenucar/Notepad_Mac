//! Native macOS Finder "Open With" / double-click / Dock drop handler.
//!
//! Registers an `NSAppleEventManager` handler for `kCoreEventClass` (`aevt`) +
//! `kAEOpenDocuments` (`odoc`) without touching `winit`'s `NSApplicationDelegate`.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use eframe::egui;

static PENDING_FILES: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
static EGUI_CTX: OnceLock<egui::Context> = OnceLock::new();

fn queue() -> &'static Mutex<Vec<PathBuf>> {
    PENDING_FILES.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn set_context(ctx: egui::Context) {
    let _ = EGUI_CTX.set(ctx);
}

pub fn take_pending_files() -> Vec<PathBuf> {
    let Ok(mut guard) = queue().lock() else {
        return Vec::new();
    };
    if guard.is_empty() {
        Vec::new()
    } else {
        std::mem::take(&mut *guard)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use objc2::rc::Retained;
    use objc2::{ClassType, define_class, msg_send, sel};
    use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager, NSObject};

    use super::{EGUI_CTX, queue};

    const K_CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    const K_AE_OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const KEY_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "NotepadMacOpenHandler"]
        struct OpenDocumentHandler;

        impl OpenDocumentHandler {
            #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
            fn handle_open_documents(
                &self,
                event: &NSAppleEventDescriptor,
                _reply: &NSAppleEventDescriptor,
            ) {
                let direct: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
                let Some(direct) = direct else {
                    return;
                };

                let mut opened = Vec::new();
                let count = direct.numberOfItems();
                if count > 0 {
                    for i in 1..=count {
                        if let Some(item) = direct.descriptorAtIndex(i)
                            && let Some(path) = extract_path(&item)
                        {
                            opened.push(path);
                        }
                    }
                } else if let Some(path) = extract_path(&direct) {
                    opened.push(path);
                }

                if !opened.is_empty() {
                    if let Ok(mut guard) = queue().lock() {
                        guard.extend(opened);
                    }
                    if let Some(ctx) = EGUI_CTX.get() {
                        ctx.request_repaint();
                    }
                }
            }
        }
    );

    fn extract_path(desc: &NSAppleEventDescriptor) -> Option<PathBuf> {
        let url = desc.fileURLValue()?;
        let path = url.path()?;
        let s = path.to_string();
        if s.is_empty() {
            None
        } else {
            Some(PathBuf::from(s))
        }
    }

    // Keep the ObjC handler alive for the full lifetime of the process.
    static HANDLER: OnceLock<usize> = OnceLock::new();

    pub fn install() {
        HANDLER.get_or_init(|| unsafe {
            let handler: Retained<OpenDocumentHandler> =
                msg_send![OpenDocumentHandler::class(), new];
            let manager = NSAppleEventManager::sharedAppleEventManager();
            let _: () = msg_send![
                &*manager,
                setEventHandler: &*handler,
                andSelector: sel!(handleOpenDocuments:withReplyEvent:),
                forEventClass: K_CORE_EVENT_CLASS,
                andEventID: K_AE_OPEN_DOCUMENTS
            ];
            // Intentionally leak one singleton NSObject handler for process lifetime.
            Retained::into_raw(handler) as usize
        });
    }
}

pub fn install() {
    #[cfg(target_os = "macos")]
    imp::install();
}
