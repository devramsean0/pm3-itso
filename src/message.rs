use crate::cvend::Card;

#[derive(Debug)]
pub enum ITCMessageType {
    CardDetected,
    CardResult,
    Error,
}

#[derive(Debug)]
pub enum MessageData {
    Text(String),
    Card(Card),
    None,
}

pub struct Message {
    pub msg_type: ITCMessageType,
    pub data: MessageData,
}
