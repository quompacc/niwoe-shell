//! What the keys plugged in say of their slots. Only reads.
use challenge_response::{config::Slot, ChallengeResponse};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut keys = ChallengeResponse::new()?;
    for device in keys.find_all_devices()? {
        let slots = keys.slots(&device)?;
        let number = if device.serial.is_some() {
            "known"
        } else {
            "hidden"
        };
        println!("{:?}, number {number}, {slots:?}", device.name);
        for slot in [Slot::Slot1, Slot::Slot2] {
            println!("  {slot:?} answers: {}", keys.answers(&device, slot)?);
        }
    }
    Ok(())
}
