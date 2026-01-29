use core::cell::RefCell;

use critical_section::Mutex;
use esp_hal::Blocking;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{Input, InputConfig, Level, Output, OutputConfig, WakeEvent};
use esp_hal::peripherals::Peripherals;
use esp_hal::rtc_cntl::Rtc;
use esp_hal::rtc_cntl::sleep::{GpioWakeupSource, RtcSleepConfig, WakeSource, WakeTriggers};
use esp_hal::timer::PeriodicTimer;
use esp_hal::timer::timg::TimerGroup;

use crate::application::fsm::{FsmState, WuduState, global_fsm};
use crate::application::handlers::wudu_isr;
use crate::hardware::gpio::Gpio;

pub static STATE: Mutex<RefCell<Option<FsmState>>> =
    Mutex::new(RefCell::new(Some(FsmState::PowerOff)));
pub static WUDU_STATE: Mutex<RefCell<Option<WuduState>>> =
    Mutex::new(RefCell::new(Some(WuduState::Idle)));
pub static TIMER: Mutex<RefCell<Option<PeriodicTimer<Blocking>>>> = Mutex::new(RefCell::new(None));

pub struct App {
    gpio: Gpio<'static>,
    rtc: Rtc<'static>,
}

impl App {
    pub fn new() -> Self {
        let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
        let peripherals = esp_hal::init(config);
        let (gpio, periodic_timer, rtc) = Self::init_peripherals(peripherals);
        critical_section::with(|cs| {
            TIMER.borrow(cs).replace(Some(periodic_timer));
        });
        App { gpio: gpio,
        rtc: rtc,
        }
    }
    pub fn run(self: &mut Self) -> ! {
        let mut is_wudu_button_pressed: bool = false;
        let mut is_power_button_pressed: bool = false;
        let mut timer_has_started: bool = false;
        let del = Delay::new();
        let mut current_state: FsmState = FsmState::PowerOff;
        let mut wudu_currrent_state: WuduState = WuduState::Idle;
        let wake_source = GpioWakeupSource::new();
        let mut wake_trigger = WakeTriggers::default();
        let mut rtc_config = RtcSleepConfig::default();
        wake_trigger.set_gpio(true);
        wake_source.apply(&self.rtc,&mut wake_trigger,&mut rtc_config);
        loop {
            critical_section::with(|cs| {
                if let Some(state) = STATE.borrow_ref(cs).as_ref()
                    && *state != current_state
                {
                    current_state = state.clone();
                }
                if let Some(wudu_state) = WUDU_STATE.borrow_ref(cs).as_ref()
                    && *wudu_state != wudu_currrent_state
                {
                    wudu_currrent_state = wudu_state.clone();
                }
            });
            global_fsm(
                &mut self.gpio,
                &mut self.rtc,
                &wake_source,
                &current_state,
                &wudu_currrent_state,
                &mut is_power_button_pressed,
                &mut is_wudu_button_pressed,
                &mut timer_has_started,
                &del,
            );
        }
    }
    fn init_peripherals(
        peripherals: Peripherals,
    ) -> (Gpio<'static>, PeriodicTimer<'static, Blocking>, Rtc<'static>) {
        let rtc = Rtc::new(peripherals.LPWR);
        let mut gpio = Gpio {
            power_button: Input::new(peripherals.GPIO32, InputConfig::default()),
            wudu_button: Input::new(peripherals.GPIO33, InputConfig::default()),
            power_off_led: Output::new(peripherals.GPIO25, Level::High, OutputConfig::default()),
            power_on_led: Output::new(peripherals.GPIO26, Level::Low, OutputConfig::default()),
            wudu_led: Output::new(peripherals.GPIO27, Level::Low, OutputConfig::default()),
            buzzer: Output::new(peripherals.GPIO14, Level::Low, OutputConfig::default()),
        };
        gpio.power_button.wakeup_enable(true,WakeEvent::HighLevel).expect("Failed to configure wake up button");
        let timer_group = TimerGroup::new(peripherals.TIMG0);
        let mut periodic_timer = PeriodicTimer::new(timer_group.timer0);
        periodic_timer.set_interrupt_handler(wudu_isr);
        periodic_timer.listen();
        return (gpio, periodic_timer, rtc);
    }
}
