use super::ConcreteBlock;
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn runtime_copy_keeps_the_captured_environment_alive() {
    let text = String::from("captured");
    let stack = ConcreteBlock::new(move |n: usize| text.len() + n);
    let heap = stack.copy();
    // SAFETY: The block signature is (usize) -> usize and the heap copy owns its captures.
    assert_eq!(unsafe { heap.call((3,)) }, 11);
    let retained = heap.clone();
    drop(heap);
    // SAFETY: The retained block still owns a runtime reference and has the same signature.
    assert_eq!(unsafe { retained.call((1,)) }, 9);
}

struct Probe(Rc<Cell<usize>>);
impl Drop for Probe {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn last_runtime_reference_disposes_the_capture_exactly_once() {
    let drops = Rc::new(Cell::new(0));
    let probe = Probe(drops.clone());
    let block = ConcreteBlock::new(move || probe.0.get()).copy();
    let retained = block.clone();
    // SAFETY: This live block takes no arguments and returns usize.
    assert_eq!(unsafe { block.call(()) }, 0);
    drop(block);
    assert_eq!(drops.get(), 0);
    drop(retained);
    assert_eq!(drops.get(), 1);
}

#[test]
fn stack_block_invokes_the_c_abi_callback() {
    let block = ConcreteBlock::new(|a: i32, b: i32| a + b);
    // SAFETY: Both arguments and the result match the closure's declared signature.
    assert_eq!(unsafe { block.call((5, 8)) }, 13);
}
