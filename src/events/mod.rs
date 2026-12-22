use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

#[derive(Event)]
#[event(broadcast(presence = "rooms.{code}", immediately))]
pub struct RoomUpdated {
    pub code: String,
    pub reason: String,
}

#[derive(Event)]
#[event(broadcast(presence = "rooms.{code}", immediately))]
pub struct MatchUpdated {
    pub code: String,
    pub match_id: u64,
    pub status: String,
    pub reason: String,
}

#[derive(Event)]
#[event(broadcast(presence = "rooms.{code}", immediately))]
pub struct WordyUpdated {
    pub code: String,
    pub match_id: u64,
    pub phase: String,
    pub round_number: u32,
    pub reason: String,
}
