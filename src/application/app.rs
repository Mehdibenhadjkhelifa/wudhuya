use core::cell::RefCell;

use critical_section::Mutex;
use defmt::info;
use esp_hal::Blocking;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig};
use esp_hal::peripherals::Peripherals;
use esp_hal::time::Duration;
use esp_hal::timer::PeriodicTimer;
use esp_hal::timer::timg::TimerGroup;

use crate::application::fsm::{FsmState, WuduState};
use crate::application::handlers::wudu_isr;
use crate::hardware::gpio::Gpio;



const SINGLE_SEQUENCE_LENGTH: u64 = 3;
static STATE : Mutex<RefCell<Option<FsmState>>> =
    Mutex::new(RefCell::new(Some(FsmState::PowerOff)));
pub static WUDU_STATE : Mutex<RefCell<Option<WuduState>>> =
    Mutex::new(RefCell::new(Some(WuduState::Idle)));
pub static TIMER : Mutex<RefCell<Option<PeriodicTimer<Blocking>>>> =
    Mutex::new(RefCell::new(None));

pub struct App{
    gpio: Gpio<'static>,
}


impl App{
    pub fn new() -> Self{
        let _config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
        let _peripherals = esp_hal::init(_config);
        let (_gpio , periodic_timer) = Self::init_peripherals(_peripherals);
        critical_section::with(|cs|{
            TIMER.borrow(cs).replace(Some(periodic_timer));
        });
        App{
            gpio: _gpio,
        }

    }
    pub fn run(self: &mut Self) -> ! {
        let mut is_wudu_button_pressed: bool = false;
        let mut is_power_button_pressed: bool = false;
        let mut timer_has_started: bool = false;
        let del = Delay::new();
        let mut current_state: FsmState = FsmState::PowerOff;
        let mut wudu_currrent_state: WuduState = WuduState::Idle;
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
                    if self.gpio.power_off_led.is_set_low(){
                        self.gpio.power_off_led.set_high();
                    }
                    if self.gpio.power_button.is_high() && !is_power_button_pressed{
                        is_power_button_pressed = true;
                        self.gpio.power_off_led.set_low();
                        critical_section::with(|cs|{
                            STATE.borrow(cs).replace(Some(FsmState::PowerOn));
                        });
                        self.gpio.buzzer.set_high();
                        del.delay_millis(200);
                        self.gpio.buzzer.set_low();
                    }else if self.gpio.power_button.is_low(){
                        is_power_button_pressed = false;
                    }
                }
                FsmState::PowerOn=> {
                    if self.gpio.power_button.is_high() && !is_power_button_pressed {
                        is_power_button_pressed = true;
                        critical_section::with(|cs|{
                            STATE.borrow(cs).replace(Some(FsmState::PowerOff));
                        });
                        if self.gpio.power_on_led.is_set_high(){
                            self.gpio.power_on_led.set_low();
                        }
                    }
                    else if self.gpio.power_button.is_low(){
                        is_power_button_pressed = false;
                        if self.gpio.power_on_led.is_set_low(){
                            self.gpio.power_on_led.set_high();
                        }
                        if self.gpio.wudu_button.is_high() && !is_wudu_button_pressed{
                            critical_section::with(|cs|{
                                STATE.borrow(cs).replace(Some(FsmState::WuduSequence));
                            });
                            is_wudu_button_pressed = true;
                            self.gpio.power_on_led.set_low();
                        }else if self.gpio.wudu_button.is_low(){
                            is_wudu_button_pressed = false;
                        }
                    }

                }
                FsmState::WuduSequence=> {
                    if self.gpio.wudu_button.is_high() && !is_wudu_button_pressed{
                        is_wudu_button_pressed = true;
                        critical_section::with(|cs|{
                            STATE.borrow(cs).replace(Some(FsmState::PowerOn));
                            WUDU_STATE.borrow(cs).replace(Some(WuduState::Idle));
                            if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut() && timer_has_started {
                                timer.cancel().expect("Failed to stop timer");
                                timer_has_started = false;
                            }
                        });
                        if self.gpio.wudu_led.is_set_high(){
                            self.gpio.wudu_led.set_low();
                        }
                        self.gpio.power_on_led.set_high();
                    }else if self.gpio.wudu_button.is_low(){
                        is_wudu_button_pressed = false;
                        critical_section::with(|cs|{
                            if let Some(timer) = TIMER.borrow_ref_mut(cs).as_mut() && !timer_has_started {
                                timer.start(Duration::from_secs(SINGLE_SEQUENCE_LENGTH)).expect("Failed to start time");
                                timer_has_started = true;
                            }
                        });
                        match wudu_currrent_state{
                            WuduState::Idle =>{
                                if self.gpio.wudu_led.is_set_high(){
                                    self.gpio.wudu_led.set_low();
                                }
                                info!("Waiting");
                            }
                            WuduState::Process=>{
                                if self.gpio.wudu_led.is_set_low(){
                                    self.gpio.wudu_led.set_high();
                                }
                            }
                        }
                    }
                }
            }
    }
}
    fn init_peripherals(peripherals: Peripherals) -> (Gpio<'static>, PeriodicTimer<'static,Blocking>){
        let gpio = Gpio{
            power_button: Input::new(peripherals.GPIO32,InputConfig::default()),
            wudu_button:  Input::new(peripherals.GPIO33,InputConfig::default()),
            power_off_led:  Output::new(peripherals.GPIO25,Level::High,OutputConfig::default()),
            power_on_led:  Output::new(peripherals.GPIO26,Level::Low,OutputConfig::default()),
            wudu_led:  Output::new(peripherals.GPIO27,Level::Low,OutputConfig::default()),
            buzzer: Output::new(peripherals.GPIO14,Level::Low,OutputConfig::default()),
        };
        let  timer_group = TimerGroup::new(peripherals.TIMG0);
        let mut periodic_timer = PeriodicTimer::new(timer_group.timer0);
        periodic_timer.set_interrupt_handler(wudu_isr);
        periodic_timer.listen();
        return (gpio, periodic_timer);
    }
}
