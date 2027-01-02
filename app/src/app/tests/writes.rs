//! Writes take turns in the order asked, and hold up nothing else.

use std::sync::mpsc::channel;
use std::time::Duration;

use super::*;

#[test]
fn turns_are_taken_in_the_order_asked() {
    let turns = Arc::new(Turns::default());
    let (done, order) = channel();
    let first = turns.take();

    let waiting: Vec<_> = (0..4)
        .map(|n| {
            let (asked, done) = (turns.clone(), done.clone());
            let thread = std::thread::spawn(move || {
                let _turn = asked.take();
                done.send(n).unwrap();
            });
            // In the queue before the next one asks.
            std::thread::sleep(Duration::from_millis(50));
            thread
        })
        .collect();
    assert!(
        order.try_recv().is_err(),
        "nobody goes before the first is done"
    );
    drop(first);

    for thread in waiting {
        thread.join().unwrap();
    }
    assert_eq!(order.try_iter().collect::<Vec<i32>>(), [0, 1, 2, 3]);
}

#[test]
fn a_turn_ends_when_its_write_panics() {
    let turns = Turns::default();

    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _turn = turns.take();
        panic!("a write gone wrong");
    }));

    assert!(panicked.is_err());
    drop(turns.take());
}
