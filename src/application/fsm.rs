use defmt::info;
use esp_hal::{delay::Delay, gpio::{Input, InputConfig},rtc_cntl::{sleep::{Ext0WakeupSource, WakeupLevel}, Rtc}, time::Duration};

use crate::{
    application::app::{STATE, TIMER, WUDU_STATE},
    hardware::gpio::Gpio,
};

const SINGLE_SEQUENCE_LENGTH: u64 = 3;
#[derive(Clone, PartialEq)]
pub enum FsmState {
    PowerOff,
    PowerOn,
    WuduSequence,
}
#[derive(Clone, PartialEq)]
pub enum WuduState {
    Idle,
    Process,
}
pub fn global_fsm(
    gpio: &mut Gpio,
    rtc: &mut Rtc,
    current_state: &FsmState,
    wudu_state: &WuduState,
    is_power_button_pressed: &mut bool,
    is_wudu_button_pressed: &mut bool,
    timer_has_started: &mut bool,
    del: &Delay,
) {
    match current_state {
        FsmState::PowerOff => {
            if gpio.power_off_led.is_set_low() {
                gpio.power_off_led.set_high();
            }
            let wake_source = Ext0WakeupSource::new(gpio.power_button_pin.reborrow(),WakeupLevel::High);
            info!("Entering deep sleep");
            del.delay_millis(5000);
            rtc.sleep_deep(&[&wake_source]);
        }
        FsmState::PowerOn => {
        let power_button = Input::new(gpio.power_button_pin.reborrow(),InputConfig::default());
            if power_button.is_high() && !*is_power_button_pressed {
                *is_power_button_pressed = true;
                critical_section::with(|cs| {
                    STATE.borrow(cs).replace(Some(FsmState::PowerOff));
                });
                if gpio.power_on_led.is_set_high() {
                    gpio.power_on_led.set_low();
                }
                gpio.buzzer.set_high();
                del.delay_millis(200);
                gpio.buzzer.set_low();
            } 
            else if power_button.is_low() {
                *is_power_button_pressed = false;
                if gpio.power_on_led.is_set_low() {
                    gpio.power_on_led.set_high();
                }
                if gpio.wudu_button.is_high() && !*is_wudu_button_pressed {
                    critical_section::with(|cs| {
                        STATE.borrow(cs).replace(Some(FsmState::WuduSequence));
                    });
                    *is_wudu_button_pressed = true;
                    gpio.power_on_led.set_low();
                } else if gpio.wudu_button.is_low() {
                    *is_wudu_button_pressed = false;
                }
            }
            drop(power_button);
        }
        FsmState::WuduSequence => {
            if gpio.wudu_button.is_high() && !*is_wudu_button_pressed {
                *is_wudu_button_pressed = true;
                critical_section::with(|cs| {
                    STATE.borrow(cs).replace(Some(FsmState::PowerOn));
                    WUDU_STATE.borrow(cs).replace(Some(WuduState::Idle));
                    if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut()
                        && *timer_has_started
                    {
                        timer.cancel().expect("Failed to stop timer");
                        *timer_has_started = false;
                    }
                });
                if gpio.wudu_led.is_set_high() {
                    gpio.wudu_led.set_low();
                }
                gpio.power_on_led.set_high();
            } else if gpio.wudu_button.is_low() {
                *is_wudu_button_pressed = false;
                critical_section::with(|cs| {
                    if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut()
                        && !*timer_has_started
                    {
                        timer
                            .start(Duration::from_secs(SINGLE_SEQUENCE_LENGTH))
                            .expect("Failed to start time");
                        *timer_has_started = true;
                    }
                });
                wudu_fsm(gpio, &wudu_state);
            }
        }
    }
}
fn wudu_fsm(gpio: &mut Gpio, wudu_state: &WuduState) {
    match wudu_state {
        WuduState::Idle => {
            if gpio.wudu_led.is_set_high() {
                gpio.wudu_led.set_low();
            }
            info!("Waiting");
        }
        WuduState::Process => {
            if gpio.wudu_led.is_set_low() {
                gpio.wudu_led.set_high();
            }
        }
    }
}
