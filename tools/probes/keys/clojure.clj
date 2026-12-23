(def rows [["B" "05"] ["A" "5"] ["C" "2"] ["D" "2"]])
(def calls (atom ""))
(defn score [[id n]]
  (swap! calls str id)
  (Integer/parseInt n))

(doseq [[label op expected trace]
        [[:sort #(apply str (map first (sort-by score rows))) "CDBA" nil]
         [:min #(first (apply min-key score rows)) "D" "BACD"]
         [:max #(first (apply max-key score rows)) "A" "BACD"]
         [:single #(first (max-key score (first rows))) "B" ""]]]
  (reset! calls "")
  (let [result (op)]
    (prn label result @calls)
    (assert (= expected result))
    (when trace (assert (= trace @calls)))))
