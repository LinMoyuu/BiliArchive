#[cfg(windows)]
mod platform {
    use std::{marker::PhantomData, rc::Rc};

    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    pub(crate) struct TaskSleepGuard {
        previous: u32,
        // The request must be cleared on the thread that made it.
        _thread_bound: PhantomData<Rc<()>>,
    }

    impl TaskSleepGuard {
        pub(crate) fn acquire() -> Result<Self, &'static str> {
            // SAFETY: The flags request only system wakefulness on the calling thread.
            let previous = unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
            if previous == 0 {
                return Err("无法阻止 Windows 自动休眠，任务继续运行");
            }
            Ok(Self {
                previous,
                _thread_bound: PhantomData,
            })
        }
    }

    impl Drop for TaskSleepGuard {
        fn drop(&mut self) {
            // SAFETY: Restore the state returned by Windows on this same thread.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | self.previous) };
        }
    }

    #[cfg(test)]
    #[test]
    fn windows_task_requests_only_system_and_releases_on_exit() {
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
        std::thread::spawn(|| {
            for fail in [false, true] {
                let task = || -> Result<(), ()> {
                    let _awake = TaskSleepGuard::acquire().unwrap();
                    // Reapply the same state to read the current flags without clearing them.
                    let active =
                        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
                    assert_ne!(active & ES_SYSTEM_REQUIRED, 0);
                    assert_eq!(active & ES_DISPLAY_REQUIRED, 0);
                    if fail {
                        Err(())
                    } else {
                        Ok(())
                    }
                };
                assert_eq!(task().is_err(), fail);
                let idle = unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
                assert_ne!(idle, 0);
                assert_eq!(idle & ES_SYSTEM_REQUIRED, 0);
            }
        })
        .join()
        .unwrap();
    }
}

#[cfg(not(windows))]
mod platform {
    pub(crate) struct TaskSleepGuard;

    impl TaskSleepGuard {
        pub(crate) fn acquire() -> Result<Self, &'static str> {
            Ok(Self)
        }
    }
}

pub(crate) use platform::TaskSleepGuard;
