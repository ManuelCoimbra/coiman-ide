//! A small list of things to do. Try it: type, complete with Ctrl+Space,
//! go to a definition with F12, and look in Problems and Outline.

mod task;

use task::{Priority, Task, TaskList};

fn main() {
    let mut list = TaskList::new();
    list.add("Write the README", Priority::High);
    list.add("Try Coiman's completion", Priority::Normal);
    list.add("Water the plants", Priority::Low);

    list.finish(1);

    for task in list.open() {
        println!("{}", describe(task));
    }
    println!("{} of {} done", list.done_count(), list.len());

    // TODO: read tasks from a file given on the command line
    let first = list.get(0).unwrap();
    println!("First: {}", first.title);
}

/// One line about a task: its mark, its priority and its title.
fn describe(task: &Task) -> String {
    let mark = if task.done { "x" } else { " " };
    format!("[{}] {:<6} {}", mark, task.priority.label(), task.title)
}
