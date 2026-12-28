//! A plan's waves ("A plan's waves" in `docs/space-format/pipeline.md`):
//! which of its open tickets can be built side by side. Wave 1 is every
//! open ticket waiting on no open ticket, wave n+1 waits only on waves 1 to
//! n; a ticket with a missing blocker, in a loop of blockers, or waiting on
//! one of those gets no wave and a [`WaveIssue`] instead. Derived, never
//! written: the stack ([`crate::pipeline`]) and a plan card's tickets
//! ([`crate::rollup`]) both read it from here.

use std::collections::{BTreeSet, HashMap};

use serde::Serialize;

/// Why an open ticket has no wave: the ids behind it, in id order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "ids", rename_all = "kebab-case")]
pub enum WaveIssue {
    /// Ids in its `blocked_by` that no ticket of the plan has.
    Missing(Vec<String>),
    /// The loop of blockers it is part of.
    Cycle(Vec<String>),
    /// The open tickets it waits on that have no wave.
    Waits(Vec<String>),
}

/// A ticket's wave, or why it has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wave {
    Number(u32),
    None(WaveIssue),
}

impl Wave {
    /// As the two fields the stack and the rollup carry.
    pub fn split(wave: Option<&Wave>) -> (Option<u32>, Option<WaveIssue>) {
        match wave {
            Some(Wave::Number(n)) => (Some(*n), None),
            Some(Wave::None(issue)) => (None, Some(issue.clone())),
            None => (None, None),
        }
    }
}

/// One ticket of a plan, as waves need it.
#[derive(Debug, Clone, Copy)]
pub struct WaveTicket<'a> {
    pub id: &'a str,
    pub done: bool,
    pub blocked_by: &'a [String],
}

/// Each open ticket's wave, by id. Done tickets are left out.
pub fn waves(tickets: &[WaveTicket<'_>]) -> HashMap<String, Wave> {
    let by_id: HashMap<&str, &WaveTicket> = tickets.iter().map(|t| (t.id, t)).collect();
    let open: Vec<&WaveTicket> = tickets.iter().filter(|t| !t.done).collect();
    // The open tickets each open ticket waits on (Done blockers are free).
    let deps = |t: &WaveTicket| -> Vec<usize> {
        t.blocked_by
            .iter()
            .filter_map(|b| open.iter().position(|o| o.id == b))
            .collect()
    };
    let graph: Vec<Vec<usize>> = open.iter().map(|t| deps(t)).collect();
    let cycles: HashMap<usize, Vec<String>> = cycles(&graph)
        .into_iter()
        .map(|(v, loop_nodes)| {
            let ids: BTreeSet<String> =
                loop_nodes.iter().map(|&j| open[j].id.to_string()).collect();
            (v, ids.into_iter().collect())
        })
        .collect();

    let mut found: Vec<Option<Wave>> = vec![None; open.len()];
    fn wave_at(
        i: usize,
        open: &[&WaveTicket],
        by_id: &HashMap<&str, &WaveTicket>,
        graph: &[Vec<usize>],
        cycles: &HashMap<usize, Vec<String>>,
        found: &mut Vec<Option<Wave>>,
    ) -> Wave {
        if let Some(w) = &found[i] {
            return w.clone();
        }
        let wave = if let Some(ids) = cycles.get(&i) {
            Wave::None(WaveIssue::Cycle(ids.clone()))
        } else {
            let missing: BTreeSet<String> = open[i]
                .blocked_by
                .iter()
                .filter(|b| !by_id.contains_key(b.as_str()))
                .cloned()
                .collect();
            if !missing.is_empty() {
                Wave::None(WaveIssue::Missing(missing.into_iter().collect()))
            } else {
                let mut highest = 0;
                let mut waits = BTreeSet::new();
                for &j in &graph[i] {
                    match wave_at(j, open, by_id, graph, cycles, found) {
                        Wave::Number(n) => highest = highest.max(n),
                        Wave::None(_) => {
                            waits.insert(open[j].id.to_string());
                        }
                    }
                }
                if waits.is_empty() {
                    Wave::Number(highest + 1)
                } else {
                    Wave::None(WaveIssue::Waits(waits.into_iter().collect()))
                }
            }
        };
        found[i] = Some(wave.clone());
        wave
    }
    (0..open.len())
        .map(|i| {
            let w = wave_at(i, &open, &by_id, &graph, &cycles, &mut found);
            (open[i].id.to_string(), w)
        })
        .collect()
}

/// The nodes in a loop (a strongly connected component of more than one
/// node, or one waiting on itself), each with its loop's nodes.
fn cycles(graph: &[Vec<usize>]) -> HashMap<usize, Vec<usize>> {
    // Tarjan's algorithm, recursive: a plan holds few tickets.
    struct Tarjan<'g> {
        graph: &'g [Vec<usize>],
        index: Vec<Option<usize>>,
        low: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        next: usize,
        components: Vec<Vec<usize>>,
    }
    impl Tarjan<'_> {
        fn visit(&mut self, v: usize) {
            self.index[v] = Some(self.next);
            self.low[v] = self.next;
            self.next += 1;
            self.stack.push(v);
            self.on_stack[v] = true;
            for &w in &self.graph[v] {
                match self.index[w] {
                    None => {
                        self.visit(w);
                        self.low[v] = self.low[v].min(self.low[w]);
                    }
                    Some(iw) if self.on_stack[w] => self.low[v] = self.low[v].min(iw),
                    Some(_) => {}
                }
            }
            if Some(self.low[v]) == self.index[v] {
                let mut component = Vec::new();
                while let Some(w) = self.stack.pop() {
                    self.on_stack[w] = false;
                    component.push(w);
                    if w == v {
                        break;
                    }
                }
                self.components.push(component);
            }
        }
    }
    let n = graph.len();
    let mut t = Tarjan {
        graph,
        index: vec![None; n],
        low: vec![0; n],
        on_stack: vec![false; n],
        stack: Vec::new(),
        next: 0,
        components: Vec::new(),
    };
    for v in 0..n {
        if t.index[v].is_none() {
            t.visit(v);
        }
    }
    t.components
        .into_iter()
        .filter(|c| c.len() > 1 || graph[c[0]].contains(&c[0]))
        .flat_map(|c| c.clone().into_iter().map(move |v| (v, c.clone())))
        .collect()
}
