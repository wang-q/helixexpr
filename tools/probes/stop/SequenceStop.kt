fun main() {
    val inputs = listOf(1, 2, 99)
    val seen = mutableListOf<Int>()
    val eager = inputs.scan(0) { state, item ->
        seen += item
        state + item
    }
    check(eager.drop(1).take(2) == listOf(1, 3) && seen == inputs)

    seen.clear()
    val states = inputs.asSequence().scan(0) { state, item ->
        seen += item
        state + item
    }
    check(states.take(1).toList() == listOf(0) && seen.isEmpty())
    check(states.take(3).toList() == listOf(0, 1, 3) && seen == listOf(1, 2))
    seen.clear()
    val steps = states.drop(1)
    check(steps.take(0).toList().isEmpty() && seen.isEmpty())
    check(steps.takeWhile { it < 3 }.toList() == listOf(1) && seen == listOf(1, 2))
    seen.clear()
    check(steps.take(2).toList() == listOf(1, 3) && seen == listOf(1, 2))

    val once = inputs.iterator().asSequence()
    check(once.take(1).toList() == listOf(1))
    check(runCatching { once.toList() }.exceptionOrNull() is IllegalStateException)

    seen.clear()
    val generated = generateSequence(0) { n ->
        seen += n
        if (n < 2) n + 1 else null
    }
    check(generated.take(3).toList() == listOf(0, 1, 2) && seen == listOf(0, 1))
    println("List scans all inputs; Sequence defers scanning and replays an Iterable")
}
