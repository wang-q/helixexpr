#lang racket/base

(define (check what actual expected)
  (unless (equal? actual expected)
    (error what "expected ~s, got ~s" expected actual)))

(define (run fold)
  (define pending '(1 2 99))
  (define trace '())
  (define (log event) (set! trace (cons event trace)))
  (define (pull)
    (cond
      [(null? pending) 'end]
      [else
       (define item (car pending))
       (set! pending (cdr pending))
       (log (list 'read item))
       item]))
  (define (record state)
    (log (list 'commit state))
    state)
  (list (fold (in-producer pull 'end) record) (reverse trace)))

(define (check-old-state source record)
  (for/fold ([state 0]) ([item source] #:break (>= state 3))
    (record (+ state item))))

(define (check-new-state source record)
  (for/fold ([state 0]) ([item source])
    (define next (+ state item))
    #:final (>= next 3)
    (record next)))

(define (check-budget source record)
  (for/fold ([state 0]) ([item source])
    (define next (+ state item))
    #:break (> next 2)
    (record next)))

(check 'break-before-body
       (run check-old-state)
       '(3 ((read 1) (commit 1) (read 2) (commit 3) (read 99))))
(check 'final-body
       (run check-new-state)
       '(3 ((read 1) (commit 1) (read 2) (commit 3))))
(check 'reject-item
       (run check-budget)
       '(1 ((read 1) (commit 1) (read 2))))
(displayln "for/fold: #:break can read one extra item; #:final keeps the last update")
