/// How soon a task should be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low,
    Normal,
    High,
}

impl Priority {
    /// A short word for lists.
    pub fn label(self) -> &'static str {
        match self {
            Priority::Low => "low",
            Priority::Normal => "normal",
            Priority::High => "high",
        }
    }
}

/// Something to do.
#[derive(Debug, Clone)]
pub struct Task {
    pub title: String,
    pub priority: Priority,
    pub done: bool,
}

/// Tasks in the order they were added.
#[derive(Debug, Default)]
pub struct TaskList {
    tasks: Vec<Task>,
}

impl TaskList {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a task and returns its number.
    pub fn add(&mut self, title: &str, priority: Priority) -> usize {
        self.tasks.push(Task { title: title.to_string(), priority, done: false });
        self.tasks.len() - 1
    }

    /// Marks a task as done. Returns false when there's no such task.
    pub fn finish(&mut self, number: usize) -> bool {
        match self.tasks.get_mut(number) {
            Some(task) => {
                task.done = true;
                true
            }
            None => false,
        }
    }

    /// The task with this number, if there is one.
    pub fn get(&self, number: usize) -> Option<&Task> {
        self.tasks.get(number)
    }

    /// The tasks not done yet, most urgent first.
    pub fn open(&self) -> Vec<&Task> {
        let mut open: Vec<&Task> = self.tasks.iter().filter(|t| !t.done).collect();
        open.sort_by(|a, b| b.priority.cmp(&a.priority));
        open
    }

    /// How many tasks are done.
    pub fn done_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.done).count()
    }

    /// How many tasks there are.
    pub fn len(&self) -> usize {
        self.tasks.len()
    }

    /// Whether the list has no tasks.
    pub fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finished_tasks_are_not_open() {
        let mut list = TaskList::new();
        let n = list.add("Test it", Priority::High);
        assert!(list.finish(n));
        assert!(list.open().is_empty());
        assert_eq!(list.done_count(), 1);
    }
}
