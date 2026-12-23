#lang racket/base
(require racket/list)

(define rows '(("B" "05") ("A" "5") ("C" "2") ("D" "2")))
(define calls "")
(define (score r)
  (set! calls (string-append calls (first r)))
  (string->number (second r)))

(define (check name op expected once?)
  (set! calls "")
  (let ([result (op)])
    (printf "~a ~a ~a\n" name result calls)
    (unless (equal? result expected) (error name "expected ~a" expected))
    (when once? (unless (equal? calls "BACD") (error name "key order")))))

(define (rank cache?)
  (apply string-append (map first (sort rows < #:key score #:cache-keys? cache?))))
(check 'comparison (lambda () (rank #f)) "CDBA" #f)
(check 'cached (lambda () (rank #t)) "CDBA" #t)
(check 'min (lambda () (first (argmin score rows))) "C" #t)
(check 'max (lambda () (first (argmax score rows))) "B" #t)
