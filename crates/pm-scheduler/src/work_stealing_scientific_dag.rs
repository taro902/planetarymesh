pub const DAG_MAX_TASKS: usize = 128;
pub const DAG_MAX_WORKERS: usize = 16;
pub const DAG_MAX_DEPS_PER_TASK: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DagError {
    InvalidWorkerId(usize),
    TaskCapacityReached,
    InvalidTaskId(u16),
    DependencyOverflow,
    TaskNotRunning,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DagTaskState {
    Empty = 0,
    Blocked = 1,
    Ready = 2,
    Running = 3,
    Completed = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DagTaskSpec {
    pub task_id: u16,
    pub owner_worker: u8,
    pub cost_units: u32,
    pub deps: [u16; DAG_MAX_DEPS_PER_TASK],
    pub dep_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TaskSlot {
    state: DagTaskState,
    owner_worker: u8,
    remaining_deps: u8,
    cost_units: u32,
    dependents: [u16; DAG_MAX_DEPS_PER_TASK],
    dependent_count: u8,
}

impl TaskSlot {
    const EMPTY: Self = Self {
        state: DagTaskState::Empty,
        owner_worker: 0,
        remaining_deps: 0,
        cost_units: 0,
        dependents: [0; DAG_MAX_DEPS_PER_TASK],
        dependent_count: 0,
    };
}

pub struct WorkStealingScientificDag {
    worker_count: usize,
    tasks: [TaskSlot; DAG_MAX_TASKS],
    task_count: usize,
    queues: [[u16; DAG_MAX_TASKS]; DAG_MAX_WORKERS],
    q_head: [usize; DAG_MAX_WORKERS],
    q_tail: [usize; DAG_MAX_WORKERS],
    steal_count: u64,
}

impl WorkStealingScientificDag {
    #[must_use]
    pub const fn try_new(worker_count: usize) -> Result<Self, DagError> {
        if worker_count == 0 || worker_count > DAG_MAX_WORKERS {
            return Err(DagError::InvalidWorkerId(worker_count));
        }
        Ok(Self {
            worker_count,
            tasks: [TaskSlot::EMPTY; DAG_MAX_TASKS],
            task_count: 0,
            queues: [[0; DAG_MAX_TASKS]; DAG_MAX_WORKERS],
            q_head: [0; DAG_MAX_WORKERS],
            q_tail: [0; DAG_MAX_WORKERS],
            steal_count: 0,
        })
    }

    #[must_use]
    pub const fn steal_count(&self) -> u64 {
        self.steal_count
    }

    #[must_use]
    pub const fn task_state(&self, task_id: u16) -> Option<DagTaskState> {
        if (task_id as usize) >= self.task_count {
            return None;
        }
        Some(self.tasks[task_id as usize].state)
    }

    fn push_local(&mut self, worker: usize, task_id: u16) {
        let tail = self.q_tail[worker];
        if tail < DAG_MAX_TASKS {
            self.queues[worker][tail] = task_id;
            self.q_tail[worker] = tail + 1;
        }
    }

    #[must_use]
    pub fn submit_task(&mut self, spec: DagTaskSpec) -> Result<u16, DagError> {
        if (spec.owner_worker as usize) >= self.worker_count {
            return Err(DagError::InvalidWorkerId(spec.owner_worker as usize));
        }
        if self.task_count >= DAG_MAX_TASKS {
            return Err(DagError::TaskCapacityReached);
        }
        if (spec.dep_count as usize) > DAG_MAX_DEPS_PER_TASK {
            return Err(DagError::DependencyOverflow);
        }

        let tid = self.task_count as u16;
        let dep_n = spec.dep_count as usize;
        let mut check = 0usize;
        while check < dep_n {
            let dep_id = spec.deps[check] as usize;
            if dep_id >= self.task_count {
                return Err(DagError::InvalidTaskId(spec.deps[check]));
            }
            if self.tasks[dep_id].state != DagTaskState::Completed {
                let mut dup = 0usize;
                while dup < check {
                    if spec.deps[dup] as usize == dep_id {
                        return Err(DagError::InvalidTaskId(spec.deps[check]));
                    }
                    dup += 1;
                }
                if (self.tasks[dep_id].dependent_count as usize) >= DAG_MAX_DEPS_PER_TASK {
                    return Err(DagError::DependencyOverflow);
                }
            }
            check += 1;
        }
        let mut unmet = 0u8;
        let mut d = 0usize;
        while d < dep_n {
            let dep_id = spec.deps[d] as usize;
            if self.tasks[dep_id].state != DagTaskState::Completed {
                let cnt = self.tasks[dep_id].dependent_count as usize;
                self.tasks[dep_id].dependents[cnt] = tid;
                self.tasks[dep_id].dependent_count += 1;
                unmet += 1;
            }
            d += 1;
        }

        let initial_state = if unmet == 0 {
            DagTaskState::Ready
        } else {
            DagTaskState::Blocked
        };
        self.tasks[tid as usize] = TaskSlot {
            state: initial_state,
            owner_worker: spec.owner_worker,
            remaining_deps: unmet,
            cost_units: spec.cost_units,
            dependents: [0; DAG_MAX_DEPS_PER_TASK],
            dependent_count: 0,
        };
        self.task_count += 1;

        if initial_state == DagTaskState::Ready {
            self.push_local(spec.owner_worker as usize, tid);
        }
        Ok(tid)
    }

    #[must_use]
    pub fn pop_or_steal(&mut self, worker_id: usize) -> Result<Option<u16>, DagError> {
        if worker_id >= self.worker_count {
            return Err(DagError::InvalidWorkerId(worker_id));
        }

        if self.q_tail[worker_id] > self.q_head[worker_id] {
            self.q_tail[worker_id] -= 1;
            let tid = self.queues[worker_id][self.q_tail[worker_id]];
            self.tasks[tid as usize].state = DagTaskState::Running;
            return Ok(Some(tid));
        }

        let mut victim: Option<(usize, usize)> = None;
        let mut w = 0;
        while w < self.worker_count {
            if w != worker_id {
                let avail = self.q_tail[w].saturating_sub(self.q_head[w]);
                if avail > 0 {
                    match victim {
                        Some((_, best_len)) if avail <= best_len => {}
                        _ => victim = Some((w, avail)),
                    }
                }
            }
            w += 1;
        }

        if let Some((vw, _)) = victim {
            let tid = self.queues[vw][self.q_head[vw]];
            self.q_head[vw] += 1;
            self.tasks[tid as usize].state = DagTaskState::Running;
            self.steal_count += 1;
            return Ok(Some(tid));
        }

        Ok(None)
    }

    #[must_use]
    pub fn complete_task(&mut self, task_id: u16) -> Result<usize, DagError> {
        let idx = task_id as usize;
        if idx >= self.task_count {
            return Err(DagError::InvalidTaskId(task_id));
        }
        if self.tasks[idx].state != DagTaskState::Running {
            return Err(DagError::TaskNotRunning);
        }
        self.tasks[idx].state = DagTaskState::Completed;

        let dep_cnt = self.tasks[idx].dependent_count as usize;
        let dependents = self.tasks[idx].dependents;
        let mut unlocked = 0usize;
        let mut i = 0;
        while i < dep_cnt {
            let child = dependents[i] as usize;
            if self.tasks[child].remaining_deps > 0 {
                self.tasks[child].remaining_deps -= 1;
                if self.tasks[child].remaining_deps == 0 {
                    self.tasks[child].state = DagTaskState::Ready;
                    let owner = self.tasks[child].owner_worker as usize;
                    self.push_local(owner, child as u16);
                    unlocked += 1;
                }
            }
            i += 1;
        }
        Ok(unlocked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_stealing_dag_steals_oldest_and_unlocks_dependents() {
        let Ok(mut dag) = WorkStealingScientificDag::try_new(2) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(t0) = dag.submit_task(DagTaskSpec {
            task_id: 0,
            owner_worker: 0,
            cost_units: 10,
            deps: [0; 4],
            dep_count: 0,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(t1) = dag.submit_task(DagTaskSpec {
            task_id: 1,
            owner_worker: 0,
            cost_units: 10,
            deps: [0; 4],
            dep_count: 0,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        let Ok(t2) = dag.submit_task(DagTaskSpec {
            task_id: 2,
            owner_worker: 0,
            cost_units: 20,
            deps: [t0, t1, 0, 0],
            dep_count: 2,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(dag.task_state(t2), Some(DagTaskState::Blocked));

        assert_eq!(dag.pop_or_steal(1), Ok(Some(t0)));
        assert_eq!(dag.steal_count(), 1);
        assert_eq!(dag.pop_or_steal(0), Ok(Some(t1)));
        assert_eq!(dag.complete_task(t0), Ok(0));
        assert_eq!(dag.complete_task(t1), Ok(1));
        assert_eq!(dag.task_state(t2), Some(DagTaskState::Ready));
        let Ok(t3) = dag.submit_task(DagTaskSpec {
            task_id: 3,
            owner_worker: 0,
            cost_units: 5,
            deps: [0; 4],
            dep_count: 0,
        }) else {
            assert_eq!(0, 1);
            return;
        };
        assert_eq!(
            dag.submit_task(DagTaskSpec {
                task_id: 4,
                owner_worker: 0,
                cost_units: 5,
                deps: [t3, t3, 0, 0],
                dep_count: 2,
            }),
            Err(DagError::InvalidTaskId(t3))
        );
        assert_eq!(dag.pop_or_steal(0), Ok(Some(t3)));
        assert_eq!(dag.complete_task(t3), Ok(0));
    }
}