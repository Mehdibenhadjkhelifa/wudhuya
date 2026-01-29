use esp_hal::{
    gpio::{Input, InputConfig, Level, Output, OutputConfig},
    peripherals::Peripherals,
};

pub struct Gpio<'a> {
    pub power_button: Input<'a>,
    pub wudu_button: Input<'a>,
    pub power_off_led: Output<'a>,
    pub power_on_led: Output<'a>,
    pub wudu_led: Output<'a>,
    pub buzzer: Output<'a>,
    //motor: Output,
}
impl Gpio<'_> {
    pub fn new(peripherals: Peripherals) -> Self {
        Gpio {
            power_button: Input::new(peripherals.GPIO32, InputConfig::default()),
            wudu_button: Input::new(peripherals.GPIO33, InputConfig::default()),
            power_off_led: Output::new(peripherals.GPIO25, Level::High, OutputConfig::default()),
            power_on_led: Output::new(peripherals.GPIO26, Level::Low, OutputConfig::default()),
            wudu_led: Output::new(peripherals.GPIO27, Level::Low, OutputConfig::default()),
            buzzer: Output::new(peripherals.GPIO14, Level::Low, OutputConfig::default()),
            //let mut motor_example = Output::new(_peripherals.GPIO12,Level::Low,OutputConfig::default()),
        }
    }
}
