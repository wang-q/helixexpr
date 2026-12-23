(def xs [1 2 99])
(def calls (atom []))
(defn step [s x]
  (let [t (+ s x)]
    (swap! calls conj [:step t])
    t))
(defn keep? [s]
  (swap! calls conj [:test s])
  (< s 3))
(defn advance [s x]
  (let [t (step s x)]
    (if (keep? t) t (reduced t))))

(def two-steps [[:step 1] [:test 1] [:step 3] [:test 3]])
(doseq [[label run want trace]
        [[:prefix #(vec (take-while keep? (rest (reductions step 0 xs)))) [1] two-steps]
         [:terminal #(reduce advance 0 xs) 3 two-steps]
         [:trajectory #(vec (rest (reductions advance 0 xs))) [1 3] two-steps]
         [:transducer #(into [] (comp (map (partial step 0)) (take-while keep?)) [1 3 102])
          [1] two-steps]
         [:mapped-vector #(vec (take-while keep? (map (partial step 0) [1 3 102])))
          [1] [[:step 1] [:step 3] [:step 102] [:test 1] [:test 3]]]]]
  (reset! calls [])
  (let [actual (run)]
    (prn label actual @calls)
    (assert (= want actual))
    (assert (= trace @calls))))
