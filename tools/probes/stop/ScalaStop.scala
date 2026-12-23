import scala.collection.mutable.ArrayBuffer

object ScalaStop {
  def main(args: Array[String]): Unit = {
    val xs = List(1, 2, 99)
    assert(xs.takeWhile(_ < 3) == List(1, 2))

    val strictTrace = ArrayBuffer.empty[Int]
    val strict = xs.scanLeft(0) { (state, item) =>
      val next = state + item
      strictTrace += next
      next
    }.drop(1).takeWhile(_ < 3)
    assert((strict, strictTrace.toList) == (List(1), List(1, 3, 102)))

    val pullTrace = ArrayBuffer.empty[Int]
    val pulled = xs.iterator.scanLeft(0) { (state, item) =>
      val next = state + item
      pullTrace += next
      next
    }.drop(1).takeWhile(_ < 3).toList
    assert((pulled, pullTrace.toList) == (List(1), List(1, 3)))

    val lazyTrace = ArrayBuffer.empty[Int]
    val lazyPrefix = LazyList(1, 2, 99).scanLeft(0) { (state, item) =>
      val next = state + item
      lazyTrace += next
      next
    }.drop(1).takeWhile(_ < 3)
    assert(lazyTrace.isEmpty)
    assert((lazyPrefix.toList, lazyTrace.toList) == (List(1), List(1, 3)))

    val boundaryTrace = ArrayBuffer.empty[Int]
    val states = xs.iterator.scanLeft(0) { (state, item) =>
      val next = state + item
      boundaryTrace += next
      next
    }.drop(1)
    val (prefix, rest) = states.span(_ < 3)
    assert((prefix ++ rest.take(1)).toList == List(1, 3))
    assert(boundaryTrace.toList == List(1, 3))

    val iterateTrace = ArrayBuffer.empty[Int]
    val generated = Iterator.iterate(0) { n =>
      iterateTrace += n
      n + 1
    }
    assert(generated.take(1).toList == List(0) && iterateTrace.isEmpty)
    assert(List.iterate(0, 3)(_ + 1) == List(0, 1, 2))

    for (count <- 0 to 6) {
      val generatedSteps = ArrayBuffer.empty[Int]
      val scannedSteps = ArrayBuffer.empty[Int]
      val fromIterate = Iterator.iterate(0) { state =>
        generatedSteps += state
        state + 1
      }.take(count).toList
      val fromScan = Iterator.continually(()).scanLeft(0) { (state, _) =>
        scannedSteps += state
        state + 1
      }.take(count).toList
      assert(fromIterate == (0 until count).toList && fromScan == fromIterate)
      assert(generatedSteps.toList == (0 until (count - 1)).toList && scannedSteps == generatedSteps)
    }

    val unfoldTrace = ArrayBuffer.empty[Int]
    def collatz(n: Int): Int = {
      unfoldTrace += n
      if (n % 2 == 0) n / 2 else 3 * n + 1
    }
    def hailstone(start: Int): List[Int] = List.unfold(Option(start)) {
      case Some(n) => Some((n, Option.when(n != 1)(collatz(n))))
      case None    => None
    }
    val hail13 = List(13, 40, 20, 10, 5, 16, 8, 4, 2, 1)
    assert(hailstone(1) == List(1) && unfoldTrace.isEmpty)
    assert(hailstone(13) == hail13 && unfoldTrace.toList == hail13.init)
    unfoldTrace.clear()
    val hail27 = hailstone(27)
    assert(hail27.size == 112 && hail27.last == 1 && hail27.max == 9232)
    assert(unfoldTrace.toList == hail27.init)

    println("List steps 1, 3, 102; Iterator and LazyList step 1, 3; all prefixes are [1]")
    println("Iterator.span retains [1, 3] without computing 102; scanLeft and iterate match for take(0..6)")
    println("List.unfold reaches 1 and retains it; hailstone(27) uses 111 transitions")
  }
}
