use std::sync::{Arc, Mutex, mpsc};
use std::thread;

/// Tipo de trabajo que puede ser ejecutado por un worker
type Job = Box<dyn FnOnce() + Send + 'static>;

pub struct ThreadPool {
    /// Sender para enviar trabajos a los workers
    sender: mpsc::Sender<Job>,
    /// Handles de los hilos workers
    workers: Vec<thread::JoinHandle<()>>,
}

impl ThreadPool {
    pub fn new(size: usize) -> Result<Self, String> {
        if size == 0 {
            return Err("El tamaño del threadpool debe ser mayor a 0".to_string());
        }

        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = Arc::new(Mutex::new(receiver));
        let mut workers = Vec::with_capacity(size);

        // Crear workers
        for _ in 0..size {
            let receiver = Arc::clone(&receiver);
            let handle = thread::spawn(move || {
                // Cada worker toma trabajos del receiver hasta que se cierre
                loop {
                    let job = {
                        let receiver_guard = match receiver.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(),
                        };

                        match receiver_guard.recv() {
                            Ok(job) => job,
                            Err(_) => break, // El sender fue cerrado
                        }
                    };
                    job();
                }
            });
            workers.push(handle);
        }

        Ok(ThreadPool { sender, workers })
    }

    pub fn execute<F>(&self, f: F) -> Result<(), String>
    where
        F: FnOnce() + Send + 'static,
    {
        let job = Box::new(f);
        self.sender
            .send(job)
            .map_err(|e| format!("Error enviando trabajo: {}", e))
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        // Cerrar el sender para indicar a los workers que terminen
        let _sender = std::mem::replace(&mut self.sender, mpsc::channel().0);
        drop(_sender);

        // Unir todos los workers
        for worker in self.workers.drain(..) {
            if let Err(e) = worker.join() {
                eprintln!("Error al unir hilo worker: {:?}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use std::time::Duration;

    #[test]
    fn test_threadpool_creation() {
        let pool = ThreadPool::new(4);
        assert!(pool.is_ok());

        let pool = pool.unwrap();
        assert_eq!(pool.workers.len(), 4);
    }

    #[test]
    fn test_threadpool_invalid_size() {
        let pool = ThreadPool::new(0);
        assert!(pool.is_err());
    }

    #[test]
    fn test_threadpool_execute() {
        let pool = ThreadPool::new(2).unwrap();
        let counter = Arc::new(AtomicUsize::new(0));

        for _ in 0..4 {
            let counter_clone = Arc::clone(&counter);
            pool.execute(move || {
                counter_clone.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        }

        // Esperar a que los trabajos se ejecuten
        thread::sleep(Duration::from_millis(50));

        assert_eq!(counter.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn test_threadpool_concurrent_execution() {
        let pool = ThreadPool::new(4).unwrap();
        let counter = Arc::new(AtomicUsize::new(0));

        for _ in 0..8 {
            let counter_clone = Arc::clone(&counter);
            pool.execute(move || {
                counter_clone.fetch_add(1, Ordering::SeqCst);
            })
            .unwrap();
        }

        // Esperar a que todos los trabajos se completen
        thread::sleep(Duration::from_millis(100));

        assert_eq!(counter.load(Ordering::SeqCst), 8);
    }

    #[test]
    fn test_threadpool_drop_behavior() {
        let counter = Arc::new(AtomicUsize::new(0));

        {
            let pool = ThreadPool::new(2).unwrap();

            for _ in 0..3 {
                let counter_clone = Arc::clone(&counter);
                pool.execute(move || {
                    counter_clone.fetch_add(1, Ordering::SeqCst);
                })
                .unwrap();
            }
            // El pool se destruye aquí
        }

        // Verificar que todos los trabajos se completaron
        assert_eq!(counter.load(Ordering::SeqCst), 3);
    }
}
