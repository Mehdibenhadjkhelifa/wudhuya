#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

use core::cell::RefCell;

use critical_section::Mutex;
use defmt::{info, warn};
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig};
use esp_hal::interrupt::Priority;
use esp_hal::time::Duration;
use esp_hal::timer::PeriodicTimer;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::{Blocking, handler, main};
use {esp_backtrace as _, esp_println as _};

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();
#[derive(Clone,PartialEq)]
enum FsmState{
    PowerOff,
    PowerOn,
    WuduSequence,
}
#[derive(Clone,PartialEq)]
enum WuduState{
    Idle,
    Process,
}
const SINGLE_SEQUENCE_LENGTH: u64 = 3;
static STATE : Mutex<RefCell<Option<FsmState>>> =
    Mutex::new(RefCell::new(Some(FsmState::PowerOff)));
static WUDU_STATE : Mutex<RefCell<Option<WuduState>>> =
    Mutex::new(RefCell::new(Some(WuduState::Idle)));
static TIMER : Mutex<RefCell<Option<PeriodicTimer<Blocking>>>> =
    Mutex::new(RefCell::new(None));
#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[main]
fn main() -> ! {
    // generator version: 1.2.0

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let _peripherals = esp_hal::init(config);
    let power_button = Input::new(_peripherals.GPIO32,InputConfig::default());
    let wudu_button = Input::new(_peripherals.GPIO33,InputConfig::default());
    let mut power_off_led = Output::new(_peripherals.GPIO25,Level::High,OutputConfig::default());
    let mut power_on_led = Output::new(_peripherals.GPIO26,Level::Low,OutputConfig::default());
    let mut wudu_led = Output::new(_peripherals.GPIO27,Level::Low,OutputConfig::default());
    let mut buzzer = Output::new(_peripherals.GPIO14,Level::Low,OutputConfig::default());
    //let mut motor_example = Output::new(_peripherals.GPIO12,Level::Low,OutputConfig::default());
    let mut is_wudu_button_pressed: bool = false;
    let mut is_power_button_pressed: bool = false;
    let mut timer_has_started: bool = false;
    let del = Delay::new();
    let mut current_state: FsmState = FsmState::PowerOff;
    let mut wudu_currrent_state: WuduState = WuduState::Idle;
    let  timer_group = TimerGroup::new(_peripherals.TIMG0);
    let mut periodic_timer = PeriodicTimer::new(timer_group.timer0);
    periodic_timer.set_interrupt_handler(wudu_isr);
    periodic_timer.listen();
    
    
    critical_section::with(|cs|{
        TIMER.borrow(cs).replace(Some(periodic_timer));
    });


    loop {
            critical_section::with(|cs|{
                if let Some(state) = STATE.borrow_ref(cs).as_ref() && *state != current_state{
                    current_state = state.clone();
                }
                if let Some(wudu_state) = WUDU_STATE.borrow_ref(cs).as_ref() && *wudu_state != wudu_currrent_state{
                    wudu_currrent_state = wudu_state.clone();
                }
            });
        match current_state{
            FsmState::PowerOff => {
                if power_off_led.is_set_low(){
                    power_off_led.set_high();
                }
                if power_button.is_high() && !is_power_button_pressed{
                    is_power_button_pressed = true;
                    power_off_led.set_low();
                    critical_section::with(|cs|{
                        STATE.borrow(cs).replace(Some(FsmState::PowerOn));
                    });
                    buzzer.set_high();
                    del.delay_millis(200);
                    buzzer.set_low();
                }else if power_button.is_low(){
                    is_power_button_pressed = false;
                }
            }
            FsmState::PowerOn=> {
                if power_button.is_high() && !is_power_button_pressed {
                    is_power_button_pressed = true;
                    critical_section::with(|cs|{
                        STATE.borrow(cs).replace(Some(FsmState::PowerOff));
                    });
                    if power_on_led.is_set_high(){
                        power_on_led.set_low();
                    }
                }
                else if power_button.is_low(){
                    is_power_button_pressed = false;
                    if power_on_led.is_set_low(){
                        power_on_led.set_high();
                    }
                    if wudu_button.is_high() && !is_wudu_button_pressed{
                        critical_section::with(|cs|{
                            STATE.borrow(cs).replace(Some(FsmState::WuduSequence));
                        });
                        is_wudu_button_pressed = true;
                        power_on_led.set_low();
                    }else if wudu_button.is_low(){
                        is_wudu_button_pressed = false;
                    }
                }

            }
            FsmState::WuduSequence=> {
                if wudu_button.is_high() && !is_wudu_button_pressed{
                    is_wudu_button_pressed = true;
                    critical_section::with(|cs|{
                        STATE.borrow(cs).replace(Some(FsmState::PowerOn));
                        WUDU_STATE.borrow(cs).replace(Some(WuduState::Idle));
                        if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut() && timer_has_started {
                            timer.cancel().expect("Failed to stop timer");
                            timer_has_started = false;
                        }
                    });
                    if wudu_led.is_set_high(){
                        wudu_led.set_low();
                    }
                    power_on_led.set_high();
                }else if wudu_button.is_low(){
                    is_wudu_button_pressed = false;
                    critical_section::with(|cs|{
                        if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut() && !timer_has_started {
                            timer.start(Duration::from_secs(SINGLE_SEQUENCE_LENGTH)).expect("Failed to start time");
                            timer_has_started = true;
                        }
                    });
                    match wudu_currrent_state{
                        WuduState::Idle =>{
                            if wudu_led.is_set_high(){
                                wudu_led.set_low();
                            }
                            info!("Waiting");
                        }
                        WuduState::Process=>{
                            if wudu_led.is_set_low(){
                                wudu_led.set_high();
                            }
                        }
                    }
                }
            }
        }
        //info!("Hello world!");
        //let delay_start = Instant::now();
        //while delay_start.elapsed() < Duration::from_millis(500) {}
    }
    // for inspiration have a look at the examples at https://github.com/esp-rs/esp-hal/tree/esp-hal-v1.0.0/examples
}
#[handler(priority = Priority::Priority1)]
fn wudu_isr(){
    warn!("Timer Triggered");
    critical_section::with(|cs|{
        if let Some(state) = WUDU_STATE.borrow_ref_mut(cs).as_mut(){
            if *state == WuduState::Idle{
                *state = WuduState::Process;
            }else{
                *state = WuduState::Idle;
            }
        }
        if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut(){
            timer.clear_interrupt();
        }
    });
}
