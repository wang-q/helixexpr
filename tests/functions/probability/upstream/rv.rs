//! rv 0.20.2 src/dist. Use the public HelixExpr probabilities and densities
//! even where the original assertion is on their logarithms.
use super::{bind, close, number, numbers};
use crate::support::both;
use helixexpr::Value::{Float, List};
use test_case::test_case;

const TOL: f64 = 1e-12;

#[test_case("dist:normal_cdf(2.3,mean=2.3,sd=0.2)", 0.5)]
#[test_case("dist:normal_cdf(-8,mean=-8,sd=100)", 0.5)]
#[test_case("dist:normal_cdf(1)", 0.841_344_746_068_542_9)]
#[test_case("dist:normal_cdf(-2)", 0.022_750_131_948_179_195)]
#[test_case("dist:normal_quantile(0.5,mean=1.2315)", 1.2315)]
#[test_case("dist:uniform_cdf(2,min=2,max=4)", 0.)]
#[test_case("dist:uniform_cdf(2.3,min=2,max=4)", 0.149_999_999_999_999_9)]
#[test_case("dist:uniform_cdf(3.3,min=2,max=4)", 0.649_999_999_999_999_9)]
#[test_case("dist:uniform_cdf(4,min=2,max=4)", 1.)]
#[test_case("dist:exponential_cdf(1.2,1.5)", 0.834_701_111_778_413_4)]
#[test_case("dist:exponential_cdf(0.2,1.5)", 0.259_181_779_318_282_2)]
#[test_case("dist:exponential_cdf(4.4,1.5)", 0.998_639_631_962_452_1)]
#[test_case("dist:exponential_quantile(0.25,1.5)", 0.191_788_048_301_187_26)]
#[test_case("dist:exponential_quantile(0.75,1.5)", 0.924_196_240_746_593_7)]
#[test_case("dist:chi_square_cdf(1.2,2.5)", 0.338_593_843_799_828_5)]
#[test_case("dist:chi_square_cdf(3.4,2.5)", 0.744_305_104_870_633_3)]
#[test_case("dist:gamma_cdf(0.5,1.2,1/3.4)", 0.759_436_544_318_054_6)]
#[test_case("dist:gamma_cdf(0.35294117647058826,1.2,1/3.4)", 0.620_918_065_523_85)]
#[test_case("dist:gamma_cdf(100,1.2,1/3.4)", 1.)]
#[test_case("dist:poisson_cdf(1,5.3)", 0.031_447_041_613_534_364)]
#[test_case("dist:poisson_cdf(5,5.3)", 0.563_473_392_288_071_7)]
#[test_case("dist:poisson_cdf(15,5.3)", 0.999_866_999_508_350_3)]
fn cdf_and_quantile(s: &str, expected: f64) {
    close(number(s), expected, TOL, s);
}

#[test_case("dist:gamma_pdf(0.1,1.2,1/3.4)", 0.753_387_589_351_045_6)]
#[test_case("dist:gamma_pdf(100,1.2,1/3.4)", -337.525_061_354_852_54)]
#[test_case(
    "dist:gamma_pdf(0.35294117647058826,1.2,1/3.4)",
    0.145_613_832_984_222_48
)]
#[test_case("dist:beta_pdf(0.5,1.5,2)", 0.282_035_069_142_401_84)]
#[test_case("dist:beta_pdf(0.01,1.5,2)", -0.990_879_588_865_227_3)]
#[test_case("dist:beta_pdf(0.99,1.5,2)", -3.288_439_513_932_521_8)]
#[test_case("dist:poisson_pmf(1,5.3)", -3.632_293_179_441_923_8)]
#[test_case("dist:poisson_pmf(5,5.3)", -1.748_957_639_991_665_8)]
#[test_case("dist:poisson_pmf(11,5.3)", -4.457_532_819_735_049)]
fn ln_pdf_and_ln_pmf(s: &str, expected: f64) {
    close(number(s).ln(), expected, TOL, s);
}

#[test]
fn binomial_ln_pmf_and_cdf() {
    let expected = [
        (-9.162_907_318_741_55, 0.000_104_857_600_000_000_06),
        (-6.454_857_117_639_339, 0.001_677_721_600_000_000_5),
        (-4.545_314_612_754_902, 0.012_294_553_600_000_008),
        (-3.159_020_251_635_010_5, 0.054_761_881_600_000_02),
        (-2.193_939_355_591_423_3, 0.166_238_617_6),
        (-1.606_152_690_689_303_8, 0.366_896_742_400_000_03),
        (-1.383_009_139_375_095, 0.617_719_398_399_999_9),
        (-1.537_159_819_202_353_5, 0.832_710_246_4),
        (-2.112_523_964_105_916_4, 0.953_642_598_4),
        (-3.211_136_252_774_024_6, 0.993_953_382_4),
        (-5.108_256_237_659_907, 1.0),
    ];
    for (k, (log_mass, probability)) in expected.into_iter().enumerate() {
        let s = format!("[dist:binomial_pmf({k},10,0.6),dist:binomial_cdf({k},10,0.6)]");
        let [pmf, cdf] = numbers(&s);
        close(pmf.ln(), log_mass, TOL, &s);
        close(cdf, probability, TOL, &s);
    }
}

#[test]
fn beta_cdf_hump_and_bowl_shaped() {
    let expected = [
        (0.1, 0.074_313_525_013_956_92, 0.255_025_266_684_626_05),
        (0.2, 0.196_773_982_019_981_59, 0.364_709_208_611_865_45),
        (0.3, 0.336_849_372_865_677_3, 0.452_127_848_994_179_57),
        (0.4, 0.480_666_204_345_593_76, 0.529_074_597_952_903),
        (0.5, 0.618_718_433_538_229_2, 0.600_364_232_133_001_5),
        (0.6, 0.743_612_802_471_823_9, 0.668_832_465_457_723_9),
        (0.7, 0.849_209_926_932_086_7, 0.736_759_020_055_199_1),
        (0.8, 0.930_204_278_639_912_5, 0.806_781_320_991_993_7),
        (0.9, 0.981_887_213_482_281_8, 0.883_788_956_770_792_1),
    ];
    for (x, hump, bowl) in expected {
        let s = format!("[dist:beta_cdf({x},1.5,2),dist:beta_cdf({x},0.5,0.7)]");
        let [a, b] = numbers(&s);
        close(a, hump, TOL, &s);
        close(b, bowl, TOL, &s);
    }
}

#[test]
fn quad_on_pdf_agrees_with_cdf_x() {
    let List(xs) = both("dist:normal_sample(100,42,mean=-2.3,sd=0.5)").unwrap() else {
        panic!()
    };
    let pdf = bind("dist:normal_pdf(@x,mean=-2.3,sd=0.5)", &["x"]);
    let cdf = bind("dist:normal_cdf(@x,mean=-2.3,sd=0.5)", &["x"]);
    let f = |x| pdf(&[Float(x)]).as_float().unwrap();
    // Composite Simpson quadrature keeps the oracle independent of our CDF.
    for value in xs.iter() {
        let x = value.as_float().unwrap();
        let h = (x + 10.) / 2048.;
        let mut sum = f(-10.) + f(x);
        for i in 1..2048 {
            let weight = if i % 2 == 0 { 2. } else { 4. };
            sum += weight * f(-10. + f64::from(i) * h);
        }
        close(
            sum * h / 3.,
            cdf(&[Float(x)]).as_float().unwrap(),
            1e-9,
            &format!("x={x}"),
        );
    }
}
