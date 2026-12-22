(defn check [case-name actual expected]
  (print (string/format "%v %j" case-name actual))
  (assert (= actual expected)))

(defn unpack [[p q]] [p q])
(check :rows (tuple ;(map unpack [[100 2] [100] [100 2 3]]))
       [[100 2] [100 nil] [100 2]])
(check :indexed [(type [1 2]) (type @[1 2]) (= [1 2] [1 2]) (= @[1 2] @[1 2])]
       [:tuple :array true false])
(check :map [(tuple ;(map inc [1 2])) (tuple ;(map inc @[1 2]))] [[2 3] [2 3]])

(def r (struct :x 1 :x 2 :note nil))
(check :fields [(get r :x) (get r :note :missing) (length r)] [2 :missing 1])
(check :order (= (struct :a 1 :b 2) (struct :b 2 :a 1)) true)
(check :tables (= (table :a 1 :b 2) (table :a 1 :b 2)) false)
(check :value (tuple ;(map identity r)) [2])
(check :entry (tuple ;(pairs r)) [[:x 2]])
(check :keys [(get (struct [1 2] 8) [1 2]) (get (struct @[1 2] 8) @[1 2] :missing)]
       [8 :missing])
