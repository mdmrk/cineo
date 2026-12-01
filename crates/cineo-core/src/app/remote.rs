use std::net::SocketAddr;

use super::state::{Effect, State};
use crate::remote::{Answer, Choice, Computer, Peer, RemoteKey};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoteState {
    pub host: Option<RemoteKey>,
    pub address: Option<SocketAddr>,
    pub name: String,
    pub peer: Option<Computer>,
    pub synced: Vec<(u64, Computer)>,
    pub choice: Option<Choice>,
    pub answers: Vec<(Peer, Answer)>,
}

impl RemoteState {
    pub fn announced(&self) -> Option<Computer> {
        self.host.zip(self.address).map(|(key, address)| Computer {
            name: self.name.clone(),
            peer: Peer { address, key },
        })
    }

    pub fn active(&self) -> Option<Choice> {
        let preferred = self.preferred()?;
        let chosen = self
            .choice
            .is_some_and(|choice| self.computer_for(choice).is_some());
        let heard = self.answer(preferred) != Some(Answer::Silent);
        if chosen && heard {
            return Some(preferred);
        }
        let known = self.known();
        let first = |wanted| {
            known
                .iter()
                .find(|(_, computer)| self.answer_of(computer) == Some(wanted))
                .map(|(choice, _)| *choice)
        };
        first(Answer::Playing)
            .or_else(|| heard.then_some(preferred))
            .or_else(|| first(Answer::Idle))
            .or(Some(preferred))
    }

    pub fn computer(&self) -> Option<&Computer> {
        self.computer_for(self.active()?)
    }

    fn preferred(&self) -> Option<Choice> {
        let synced = |device| self.synced.iter().any(|(d, _)| *d == device);
        match self.choice {
            Some(Choice::Synced(device)) if synced(device) => Some(Choice::Synced(device)),
            _ if self.peer.is_some() => Some(Choice::Paired),
            _ => self
                .synced
                .first()
                .map(|(device, _)| Choice::Synced(*device)),
        }
    }

    fn known(&self) -> Vec<(Choice, &Computer)> {
        self.peer
            .iter()
            .map(|computer| (Choice::Paired, computer))
            .chain(
                self.synced
                    .iter()
                    .map(|(device, computer)| (Choice::Synced(*device), computer)),
            )
            .collect()
    }

    fn computer_for(&self, choice: Choice) -> Option<&Computer> {
        match choice {
            Choice::Paired => self.peer.as_ref(),
            Choice::Synced(device) => self
                .synced
                .iter()
                .find(|(d, _)| *d == device)
                .map(|(_, computer)| computer),
        }
    }

    fn answer(&self, choice: Choice) -> Option<Answer> {
        self.computer_for(choice)
            .and_then(|computer| self.answer_of(computer))
    }

    fn answer_of(&self, computer: &Computer) -> Option<Answer> {
        self.answers
            .iter()
            .find(|(peer, _)| *peer == computer.peer)
            .map(|(_, answer)| *answer)
    }
}

pub(crate) fn find(state: &State) -> Vec<Effect> {
    let mut peers: Vec<Peer> = Vec::new();
    for (_, computer) in state.remote.known() {
        if !peers.contains(&computer.peer) {
            peers.push(computer.peer);
        }
    }
    if peers.is_empty() {
        Vec::new()
    } else {
        vec![Effect::AskComputers(peers)]
    }
}

pub(crate) fn answered(state: &mut State, answers: Vec<(Peer, Answer)>) -> Vec<Effect> {
    state.remote.answers = answers;
    Vec::new()
}

pub(crate) fn listening(
    state: &mut State,
    address: Option<SocketAddr>,
    name: String,
) -> Vec<Effect> {
    state.remote.address = address;
    state.remote.name = name;
    Vec::new()
}

pub(crate) fn restore(
    state: &mut State,
    host: Option<RemoteKey>,
    peer: Option<Computer>,
    choice: Option<Choice>,
) -> Vec<Effect> {
    state.remote.host = host;
    state.remote.peer = peer;
    state.remote.choice = choice;
    host.map(|key| Effect::ServeRemote(Some(key)))
        .into_iter()
        .collect()
}

pub(crate) fn set_host(state: &mut State, host: Option<RemoteKey>) -> Vec<Effect> {
    if state.remote.host == host {
        return Vec::new();
    }
    state.remote.host = host;
    vec![Effect::SaveRemoteHost(host), Effect::ServeRemote(host)]
}

pub(crate) fn set_peer(state: &mut State, peer: Option<Computer>) -> Vec<Effect> {
    if state.remote.peer == peer {
        return Vec::new();
    }
    let choice = match (&peer, state.remote.choice) {
        (Some(_), _) => Some(Choice::Paired),
        (None, Some(Choice::Paired)) => None,
        (None, other) => other,
    };
    state.remote.peer.clone_from(&peer);
    let mut effects = vec![Effect::SaveRemotePeer(peer)];
    if choice != state.remote.choice {
        state.remote.choice = choice;
        effects.push(Effect::SaveRemoteChoice(choice));
    }
    effects
}

pub(crate) fn choose(state: &mut State, choice: Choice) -> Vec<Effect> {
    if state.remote.choice == Some(choice) {
        return Vec::new();
    }
    state.remote.choice = Some(choice);
    vec![Effect::SaveRemoteChoice(Some(choice))]
}
