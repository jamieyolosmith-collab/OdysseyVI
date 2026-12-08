//! One opt-in waypoint street race per server, using ordinary chat, waypoints and driver state.

use super::*;

#[derive(Debug)]
pub(super) struct Race {
    organiser: u16,
    finish: [f32; 3],
    entrants: Vec<u16>,
    started: Option<Instant>,
    pub(super) expires: Instant,
}

impl Server {
    pub(super) fn race_command(
        &mut self,
        from: SocketAddr,
        args: &str,
        now: Instant,
    ) -> Vec<(SocketAddr, Msg)> {
        let player = &self.players[&from];
        let id = player.id;
        let name = player.name.clone();
        let mut audience = Some(from);
        let message = match args.trim() {
            "create" if self.race.is_none() => {
                let Some((finish, when)) = player.race_waypoint else {
                    return self.server_chat(
                        audience,
                        "Share your map waypoint first. It will be the finish line.",
                    );
                };
                if now.duration_since(when) > Duration::from_secs(180) {
                    return self
                        .server_chat(audience, "That waypoint expired. Share the finish again.");
                }
                self.race = Some(Race {
                    organiser: id,
                    finish,
                    entrants: vec![id],
                    started: None,
                    expires: now + Duration::from_secs(600),
                });
                audience = None;
                format!("{name} opened a street race. Line up beside them and type /race join.")
            }
            "create" => "A race is already open.".into(),
            "join" | "start" | "cancel" | "leave" if self.race.is_none() => {
                "No race is open.".into()
            }
            "join" => {
                let race = self.race.as_mut().unwrap();
                if race.started.is_some() {
                    "This race has started.".into()
                } else if race.entrants.contains(&id) {
                    "You are already entered.".into()
                } else {
                    race.entrants.push(id);
                    audience = None;
                    format!("{name} joined the race.")
                }
            }
            "start" | "cancel" if self.race.as_ref().unwrap().organiser != id => {
                "Only the organiser can do that.".into()
            }
            "cancel" => {
                self.race = None;
                audience = None;
                "Race cancelled.".into()
            }
            "leave" => {
                let was_host = self.race.as_ref().unwrap().organiser == id;
                self.leave_race(id);
                if was_host {
                    audience = None;
                    "Organiser left. Race cancelled.".into()
                } else {
                    "You are out of the race.".into()
                }
            }
            "finish" if self.race.as_ref().is_some_and(|r| r.entrants.contains(&id)) => {
                let finish = self.race.as_ref().unwrap().finish;
                return self.race_marker(finish, &[from]);
            }
            "start" => {
                let race = self.race.as_mut().unwrap();
                if race.started.is_some() {
                    return self.server_chat(audience, "Race already started.");
                }
                let Some(grid) = player.at else {
                    return self.server_chat(audience, "Waiting for your position.");
                };
                if race.entrants.len() < 2 {
                    return self.server_chat(audience, "At least two drivers must join.");
                }
                if (grid[0] - race.finish[0]).hypot(grid[1] - race.finish[1]) < 100.0 {
                    return self.server_chat(audience, "Line up at least 100 m from the finish.");
                }
                if !race.entrants.iter().all(|n| {
                    self.players.values().any(|p| {
                        p.id == *n
                            && p.vehicle != 0
                            && p.seat == -1
                            && p.at.is_some_and(|a| apart(a, grid) <= 40.0)
                    })
                }) {
                    return self.server_chat(
                        audience,
                        "All entrants must be driving within 40 m of the organiser.",
                    );
                }
                race.started = Some(now);
                race.expires = now + Duration::from_secs(600);
                // Send the finish again so entrants who missed the original waypoint can see it.
                let finish = race.finish;
                let mut out = self.server_chat(
                    None,
                    "GO! First driver within 15 m of the shared waypoint wins.",
                );
                let racers: Vec<_> = self
                    .players
                    .iter()
                    .filter(|(_, p)| self.race.as_ref().unwrap().entrants.contains(&p.id))
                    .map(|(a, _)| *a)
                    .collect();
                out.extend(self.race_marker(finish, &racers));
                return out;
            }
            _ => "Street race: /race create, join, start, leave or cancel.".into(),
        };
        self.server_chat(audience, &message)
    }

    fn race_marker(&mut self, at: [f32; 3], racers: &[SocketAddr]) -> Vec<(SocketAddr, Msg)> {
        self.said = self.said.wrapping_add(1).max(1);
        let msg = Msg::Relay(Event {
            from: 0,
            n: self.said,
            what: What::Ping {
                kind: proto::PING_WAYPOINT,
                x: at[0],
                y: at[1],
                z: at[2],
            },
        });
        racers.iter().map(|addr| (*addr, msg.clone())).collect()
    }

    pub(super) fn leave_race(&mut self, id: u16) {
        if let Some(race) = &mut self.race {
            race.entrants.retain(|n| *n != id);
            if race.organiser == id {
                self.race = None;
            }
        }
    }

    pub(super) fn race_finish(&mut self, state: &proto::State, now: Instant) -> bool {
        let Some(race) = &self.race else { return false };
        if race.started.is_none()
            || now >= race.expires
            || state.vehicle == 0
            || state.seat != -1
            || !race.entrants.contains(&state.id)
            || !((state.x - race.finish[0]).hypot(state.y - race.finish[1]) <= 15.0)
        {
            return false;
        }
        self.race = None;
        true
    }
}
