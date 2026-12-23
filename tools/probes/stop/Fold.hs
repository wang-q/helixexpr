module Main (main) where

import Control.Exception (ErrorCall, evaluate, try)
import qualified Data.List as List

check :: (Eq a, Show a) => String -> a -> a -> IO ()
check name actual expected
  | actual == expected = pure ()
  | otherwise = fail (name ++ ": expected " ++ show expected ++ ", got " ++ show actual)

takeThrough :: (a -> Bool) -> [a] -> [a]
takeThrough _ [] = []
takeThrough keep (state : rest) =
  state : if keep state then takeThrough keep rest else []

main :: IO ()
main = do
  let input = [1, 2] ++ error "unexpected tail" :: [Int]
      states = drop 1 (scanl (+) 0 input)
      step item rest state =
        let next = state + item
        in if next < 3 then rest next else next
  check "exclusive scan" (takeWhile (< 3) states) [1]
  check "inclusive scan" (takeThrough (< 3) states) [1, 3]
  check "lazy fold" (foldr step id input 0) 3
  check "first state" (take 1 (iterate (const (error "unexpected update")) (0 :: Int))) [0]
  strict <- try (evaluate (List.foldl' (\s x -> if s < 3 then s + x else s) 0 input))
    :: IO (Either ErrorCall Int)
  case strict of
    Left _ -> putStrLn "scanl and foldr skip the tail; foldl' still traverses it"
    Right _ -> fail "foldl' should have inspected the tail"
