//! Validate inputs and charge deterministic costs before any numerical work.
mod continuous;
mod core;
mod discrete;
mod inference;
mod precise;
mod special;
mod statistics;

use self::{
    core::{Meter, Normal, Stream, Uniform},
    discrete::Count,
    precise::Pair,
};
use super::{Options, Probability, Probability::*};
use crate::{
    Kind, LimitReason, Value,
    Value::*,
    diagnostic::EvalState,
    value::{exact_index, number},
};

fn finite(v: &Value) -> Result<f64, Kind> {
    let x = number(v)?;
    x.is_finite().then_some(x).ok_or(Kind::Domain)
}

fn precise_number(v: &Value) -> Result<Pair, Kind> {
    match v {
        Int(i) => Ok(Pair::from(*i)),
        _ => finite(v).map(|x| Pair(x, 0.)),
    }
}

fn positive(v: &Value) -> Result<f64, Kind> {
    let x = finite(v)?;
    (x > 0.0).then_some(x).ok_or(Kind::Domain)
}

fn half(v: &Value) -> Result<f64, Kind> {
    Ok((0.5 * positive(v)?).max(f64::from_bits(1)))
}

fn probability(v: &Value) -> Result<f64, Kind> {
    let p = number(v)?;
    (0.0..=1.0).contains(&p).then_some(p).ok_or(Kind::Domain)
}

fn boolean(v: &Value) -> Result<bool, Kind> {
    match v {
        Bool(b) => Ok(*b),
        _ => Err(Kind::Type),
    }
}

fn nonnegative_int(v: &Value) -> Result<i64, Kind> {
    let n = exact_index(v)?;
    (n >= 0).then_some(n).ok_or(Kind::Domain)
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Density,
    Cdf,
    Quantile,
    Sample,
    Statistic,
}

enum Law {
    Uniform(Uniform),
    Normal(Normal),
    Student(f64),
    Count(Count),
    Exponential(f64),
    Gamma(f64, f64),
    Beta(f64, f64),
    Fisher(f64, f64),
}

impl Probability {
    fn action(self) -> Action {
        match self {
            UniformPdf | NormalPdf | TPdf | BinomialPmf | PoissonPmf
            | ExponentialPdf | GammaPdf | BetaPdf | ChiSquarePdf | FPdf => {
                Action::Density
            }
            UniformCdf | NormalCdf | TCdf | BinomialCdf | PoissonCdf
            | ExponentialCdf | GammaCdf | BetaCdf | ChiSquareCdf | FCdf => Action::Cdf,
            UniformQuantile | NormalQuantile | TQuantile | BinomialQuantile
            | PoissonQuantile | ExponentialQuantile | GammaQuantile | BetaQuantile
            | ChiSquareQuantile | FQuantile => Action::Quantile,
            UniformSample | NormalSample | TSample | BinomialSample | PoissonSample
            | ExponentialSample | GammaSample | BetaSample | ChiSquareSample
            | FSample => Action::Sample,
            Median
            | Quantile
            | MedianAbsDev
            | Rank
            | Var
            | Sd
            | Cov
            | Cor
            | OneSampleT
            | PairedT
            | WelchT
            | PearsonCor
            | ExactBinomial
            | ChiSquareIndependence
            | AdjustP => Action::Statistic,
        }
    }

    pub(super) fn can_fold(self) -> bool {
        !matches!(self.action(), Action::Sample | Action::Statistic)
    }

    pub(super) fn apply(
        self,
        args: &[Value],
        options: Options<'_>,
        budget: &mut EvalState,
    ) -> Result<Value, Kind> {
        let action = self.action();
        let params = &args[if action == Action::Sample { 2 } else { 1 }..];
        let law = match self {
            UniformPdf | UniformCdf | UniformQuantile | UniformSample => {
                let lo = options.get(0).map_or(Ok(Pair::default()), precise_number)?;
                let hi = options.get(1).map_or(Ok(Pair(1., 0.)), precise_number)?;
                if lo >= hi {
                    return Err(Kind::Domain);
                }
                Law::Uniform(Uniform(lo, hi))
            }
            NormalPdf | NormalCdf | NormalQuantile | NormalSample => {
                Law::Normal(Normal(
                    options.get(0).map_or(Ok(Pair::default()), precise_number)?,
                    options.get(1).map_or(Ok(1.), positive)?,
                ))
            }
            TPdf | TCdf | TQuantile | TSample => Law::Student(positive(&params[0])?),
            BinomialPmf | BinomialCdf | BinomialQuantile | BinomialSample => Law::Count(
                Count::Binomial(nonnegative_int(&params[0])?, probability(&params[1])?),
            ),
            PoissonPmf | PoissonCdf | PoissonQuantile | PoissonSample => {
                let rate = precise_number(&params[0])?;
                if rate.0 < 0. {
                    return Err(Kind::Domain);
                }
                Law::Count(Count::Poisson(rate))
            }
            ExponentialPdf | ExponentialCdf | ExponentialQuantile
            | ExponentialSample => Law::Exponential(positive(&params[0])?),
            GammaPdf | GammaCdf | GammaQuantile | GammaSample => {
                Law::Gamma(positive(&params[0])?, positive(&params[1])?)
            }
            BetaPdf | BetaCdf | BetaQuantile | BetaSample => {
                Law::Beta(positive(&params[0])?, positive(&params[1])?)
            }
            ChiSquarePdf | ChiSquareCdf | ChiSquareQuantile | ChiSquareSample => {
                Law::Gamma(half(&params[0])?, 2.)
            }
            FPdf | FCdf | FQuantile | FSample => {
                Law::Fisher(half(&params[0])?, half(&params[1])?)
            }
            Median | Quantile | MedianAbsDev | Rank | Var | Sd | Cov | Cor => {
                return statistics::apply(self, args, budget);
            }
            _ => return inference::apply(self, args, options, budget),
        };
        if action == Action::Sample {
            let n = nonnegative_int(&args[0])?;
            let seed = exact_index(&args[1])?;
            let n = usize::try_from(n).map_err(|_| budget.limit(LimitReason::Work))?;
            return law.sample(n, seed, budget);
        }
        let upper = if matches!(action, Action::Cdf | Action::Quantile) {
            let index = if matches!(law, Law::Uniform(_) | Law::Normal(_)) {
                2
            } else {
                0
            };
            options.get(index).map_or(Ok(false), boolean)?
        } else {
            false
        };
        let x = if action == Action::Quantile {
            probability(&args[0])?
        } else {
            let x = number(&args[0])?;
            if x.is_nan() {
                return Err(Kind::Domain);
            }
            x
        };
        budget.spend(law.cost(action))?;
        if let Law::Count(count) = law
            && action != Action::Quantile
        {
            return count
                .observe(&args[0], action, upper)
                .map(Float)
                .map_err(|_| budget.limit(LimitReason::Iterations));
        }
        let input = match args[0] {
            Int(i) => Pair::from(i),
            _ => Pair(x, 0.),
        };
        law.calculate(action, input, upper, budget)
    }
}

impl Law {
    // Each sample costs one quantile and one output position. No charge
    // depends on platform-specific rounding or the number of Newton steps.
    fn cost(&self, action: Action) -> usize {
        let (pdf, cdf, inverse) = match self {
            Self::Uniform(_) => (1, 1, 1),
            Self::Normal(_) => (4, 24, 64),
            Self::Student(_) => (12, 40, 96),
            Self::Exponential(_) => (4, 4, 4),
            Self::Count(_) => (16, 48, 160),
            Self::Gamma(..) | Self::Beta(..) | Self::Fisher(..) => (16, 48, 256),
        };
        match action {
            Action::Density => pdf,
            Action::Cdf => cdf,
            Action::Quantile | Action::Sample => inverse,
            Action::Statistic => unreachable!(),
        }
    }

    fn sample(
        &self,
        n: usize,
        seed: i64,
        budget: &mut EvalState,
    ) -> Result<Value, Kind> {
        let total = n
            .checked_mul(self.cost(Action::Quantile) + 1)
            .ok_or_else(|| budget.limit(LimitReason::Work))?;
        budget.spend(total)?;
        let mut result = Vec::new();
        result
            .try_reserve_exact(n)
            .map_err(|_| budget.limit(LimitReason::Work))?;
        let mut stream = Stream::new(seed);
        for _ in 0..n {
            let p = core::unit(stream.word());
            result.push(self.calculate(Action::Quantile, Pair(p, 0.), false, budget)?);
        }
        Ok(List(result.into()))
    }

    fn calculate(
        &self,
        action: Action,
        input: Pair,
        upper: bool,
        budget: &mut EvalState,
    ) -> Result<Value, Kind> {
        use Action::*;
        let x = input.0;
        // Even the general Student inverse uses at most 64 * (128 + 1)
        // iterations plus ten shifts and a possible overflow boundary check.
        let m = &mut Meter(8500);
        let result = match (self, action) {
            (Self::Uniform(u), Density) => Ok(u.density(input)),
            (Self::Uniform(u), Cdf) => Ok(u.prob(input, upper)),
            (Self::Uniform(u), Quantile) => Ok(u.quantile(x, upper)),
            (Self::Normal(n), Density) => Ok(n.density(input)),
            (Self::Normal(n), Cdf) => n.prob(input, upper, m),
            (Self::Normal(n), Quantile) => n.quantile(x, upper, m),
            (Self::Student(df), Density) => core::t_density(x, *df, m),
            (Self::Student(df), Cdf) => core::t_prob(x, *df, upper, m),
            (Self::Student(df), Quantile) => core::t_quantile(x, *df, upper, m),
            (Self::Count(count), Quantile) => {
                return count.quantile(x, upper).map(Int).map_err(|kind| {
                    if kind == Kind::Limit {
                        budget.limit(LimitReason::Iterations)
                    } else {
                        kind
                    }
                });
            }
            (Self::Exponential(rate), _) => {
                continuous::exponential(*rate, action, x, upper)
            }
            (Self::Gamma(a, s), _) => continuous::gamma(*a, *s, action, x, upper),
            (Self::Beta(a, b), _) => continuous::beta(*a, *b, action, x, upper),
            (Self::Fisher(a, b), _) => continuous::fisher(*a, *b, action, x, upper),
            _ => unreachable!(),
        };
        result
            .map(Float)
            .map_err(|_| budget.limit(LimitReason::Iterations))
    }
}
