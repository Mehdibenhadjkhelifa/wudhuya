use defmt::warn;
use esp_hal::{handler, interrupt::Priority};

use crate::application::{
    app::{TIMER, WUDU_STATE},
    fsm::WuduState,
};

#[handler(priority = Priority::Priority1)]
pub fn wudu_isr() {
    warn!("Timer Triggered");
    critical_section::with(|cs| {
        if let Some(state) = WUDU_STATE.borrow_ref_mut(cs).as_mut() {
            if *state == WuduState::Idle {
                *state = WuduState::Process;
            } else {
                *state = WuduState::Idle;
            }
        }
        if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut() {
            timer.clear_interrupt();
        }
    });
}
