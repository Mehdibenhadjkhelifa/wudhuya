


#[derive(Clone,PartialEq)]
pub enum FsmState{
    PowerOff,
    PowerOn,
    WuduSequence,
}
#[derive(Clone,PartialEq)]
pub enum WuduState{
    Idle,
    Process,
}
