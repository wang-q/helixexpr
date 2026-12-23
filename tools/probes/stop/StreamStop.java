import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Stream;

import static java.util.stream.Collectors.toList;

public class StreamStop {
    public static void main(String[] args) {
        List<Integer> steps = new ArrayList<>();
        Stream<Integer> prefix = Stream.iterate(0, n -> {
            steps.add(n);
            return n + 1;
        }).limit(3);
        if (!steps.isEmpty()) throw new AssertionError(steps);
        List<Integer> states = prefix.collect(toList());
        if (!states.equals(Arrays.asList(0, 1, 2)) || !steps.equals(Arrays.asList(0, 1))) {
            throw new AssertionError(states + " " + steps);
        }

        int firstMatch = Stream.of(1, 2, 99).filter(n -> {
            if (n == 99) throw new AssertionError("unneeded input");
            return n >= 2;
        }).findFirst().get();
        if (firstMatch != 2) throw new AssertionError(firstMatch);

        List<Integer> visited = new ArrayList<>();
        int sum = Stream.of(1, 2, 99).reduce(0, (state, item) -> {
            visited.add(item);
            return state < 3 ? state + item : state;
        });
        if (sum != 3 || !visited.equals(Arrays.asList(1, 2, 99))) {
            throw new AssertionError(sum + " " + visited);
        }

        System.out.println("iterate + limit: " + states + "; step inputs " + steps);
        System.out.println("findFirst: " + firstMatch + "; skipped 99");
        System.out.println("reduce: " + sum + "; visited " + visited);
    }
}
