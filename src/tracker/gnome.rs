use crate::model::ActiveWindow;
use async_channel::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn spawn(
    tx: Sender<ActiveWindow>,
    stop: Arc<AtomicBool>,
) -> Option<std::thread::JoinHandle<()>> {
    let client = crate::gnome::GnomeClient::connect().ok()?;
    std::thread::Builder::new()
        .name("crosshair-focus-gnome".to_string())
        .spawn(move || {
            let mut last = ActiveWindow::default();
            while !stop.load(Ordering::Relaxed) {
                if let Ok(info) = client.focus() {
                    if info != last {
                        if tx.send_blocking(info.clone()).is_err() {
                            break;
                        }
                        last = info;
                    }
                }
                sleep(stop.as_ref(), 500);
            }
        })
        .ok()
}

fn sleep(stop: &AtomicBool, millis: u64) {
    let step = 100;
    let mut waited = 0;
    while waited < millis && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(std::time::Duration::from_millis(step));
        waited += step;
    }
}
