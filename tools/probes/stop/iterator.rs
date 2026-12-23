use std::ops::ControlFlow::{Break, Continue};

fn main() {
    let mut input = [1, 2, 99].into_iter();
    let mut steps = Vec::new();
    let result = input.try_fold(0, |state, item| {
        let next = state + item;
        steps.push(next);
        if next >= 3 {
            Break(next)
        } else {
            Continue(next)
        }
    });
    assert_eq!(
        (result, steps, input.next()),
        (Break(3), vec![1, 3], Some(99))
    );

    let mut input = [1, 2, 99].into_iter();
    // Stop at the first item that would exceed the budget and keep the old total.
    let result = input.try_fold(0, |state, item| {
        if state + item > 2 {
            Break(state)
        } else {
            Continue(state + item)
        }
    });
    assert_eq!((result, input.next()), (Break(1), Some(99)));

    let mut steps = Vec::new();
    let prefix = [1, 2, 99]
        .into_iter()
        .scan(0, |state, item| {
            *state += item;
            steps.push(*state);
            Some(*state)
        })
        .take_while(|state| *state < 3)
        .collect::<Vec<_>>();
    assert_eq!((prefix, steps), (vec![1], vec![1, 3]));

    let mut steps = Vec::new();
    let mut input = [1, 2, 99].into_iter();
    let mut state = 0;
    let inclusive = std::iter::from_fn(|| {
        if state >= 3 {
            return None;
        }
        state += input.next()?;
        steps.push(state);
        Some(state)
    })
    .collect::<Vec<_>>();
    assert_eq!(
        (inclusive, steps, input.next()),
        (vec![1, 3], vec![1, 3], Some(99))
    );
    let mut updates = Vec::new();
    let initial = std::iter::successors(Some(0), |state| {
        updates.push(*state);
        Some(state + 1)
    })
    .take(1)
    .collect::<Vec<_>>();
    assert_eq!((initial, updates), (vec![0], vec![0]));
    println!(
        "try_fold: keep 3 or reject 2 and keep 1; scan: prefix [1] or inclusive [1, 3]"
    );
}
