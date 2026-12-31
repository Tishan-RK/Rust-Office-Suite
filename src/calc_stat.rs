//! Distributions and the special functions behind them.
use std::f64::consts::PI;
/// The logarithm of the gamma function (Lanczos).
pub fn ln_gamma(x:f64)->f64{
    if x<0.5{return (PI/(PI*x).sin().abs()).ln()-ln_gamma(1.0-x);}const G:[f64;9]=[0.99999999999980993,676.5203681218851,-1259.1392167224028,771.32342877765313,-176.61502916214059,12.507343278686905,-0.13857109526572012,9.9843695780195716e-6,1.5056327351493116e-7];
    let x=x-1.0;let t=x+7.5;let s=G[1..].iter().enumerate().fold(G[0],|s,(i,g)|s+g/(x+i as f64+1.0));0.5*(2.0*PI).ln()+(x+0.5)*t.ln()-t+s.ln()
}
pub fn gamma(x:f64)->f64{if x>0.0&&x.fract()==0.0&&x<=171.0{return (1..x as u64).fold(1.0,|p,i|p*i as f64);}if x<0.5{PI/((PI*x).sin()*gamma(1.0-x))}else{ln_gamma(x).exp()}}
/// The lower part of the regularised incomplete gamma function.
pub fn gamma_p(a:f64,x:f64)->f64{if x<=0.0{return 0.0;}if x<a+1.0{let mut s=1.0/a;let mut t=s;let mut n=a;for _ in 0..10000{n+=1.0;t*=x/n;s+=t;if t.abs()<s.abs()*1e-17{break;}}s*(-x+a*x.ln()-ln_gamma(a)).exp()}else{1.0-gamma_q(a,x)}}
pub fn gamma_q(a:f64,x:f64)->f64{if x<=0.0{return 1.0;}if x<a+1.0{return 1.0-gamma_p(a,x);}let mut b=x+1.0-a;let mut c=1e300;let mut d=1.0/b;let mut h=d;for i in 1..10000{let n=-(i as f64)*(i as f64-a);b+=2.0;d=n*d+b;if d.abs()<1e-300{d=1e-300;}c=b+n/c;if c.abs()<1e-300{c=1e-300;}d=1.0/d;let e=d*c;h*=e;if (e-1.0).abs()<1e-16{break;}}(-x+a*x.ln()-ln_gamma(a)).exp()*h}
pub fn erf(x:f64)->f64{if x<0.0{-gamma_p(0.5,x*x)}else{gamma_p(0.5,x*x)}}
pub fn erfc(x:f64)->f64{if x<0.0{1.0+gamma_p(0.5,x*x)}else{gamma_q(0.5,x*x)}}
/// The regularised incomplete beta function.
pub fn beta_i(a:f64,b:f64,x:f64)->f64{
    if x<=0.0{return 0.0;}if x>=1.0{return 1.0;}let front=(ln_gamma(a+b)-ln_gamma(a)-ln_gamma(b)+a*x.ln()+b*(-x).ln_1p()).exp();
    let part=|a:f64,b:f64,x:f64|{let mut c=1.0;let mut d=1.0-(a+b)*x/(a+1.0);if d.abs()<1e-300{d=1e-300;}d=1.0/d;let mut h=d;for m in 1..20000{let m=m as f64;let fix=|v:f64|if v.abs()<1e-300{1e-300}else{v};let n=m*(b-m)*x/((a+2.0*m-1.0)*(a+2.0*m));d=1.0/fix(1.0+n*d);c=fix(1.0+n/c);h*=d*c;let n=-(a+m)*(a+b+m)*x/((a+2.0*m)*(a+2.0*m+1.0));d=1.0/fix(1.0+n*d);c=fix(1.0+n/c);let e=d*c;h*=e;if (e-1.0).abs()<1e-16{break;}}h};
    if x<(a+1.0)/(a+b+2.0){front*part(a,b,x)/a}else{1.0-front*part(b,a,1.0-x)/b}
}
pub fn normal(z:f64)->f64{0.5*erfc(-z/2f64.sqrt())}
pub fn density(z:f64)->f64{(-0.5*z*z).exp()/(2.0*PI).sqrt()}
/// The inverse normal distribution (Acklam, made exact with two steps).
pub fn normal_inv(p:f64)->f64{
    const A:[f64;6]=[-3.969683028665376e+01,2.209460984245205e+02,-2.759285104469687e+02,1.383577518672690e+02,-3.066479806614716e+01,2.506628277459239e+00];const B:[f64;5]=[-5.447609879822406e+01,1.615858368580409e+02,-1.556989798598866e+02,6.680131188771972e+01,-1.328068155288572e+01];
    const C:[f64;6]=[-7.784894002430293e-03,-3.223964580411365e-01,-2.400758277161838e+00,-2.549732539343734e+00,4.374664141464968e+00,2.938163982698783e+00];const D:[f64;4]=[7.784695709041462e-03,3.224671290700398e-01,2.445134137142996e+00,3.754408661907416e+00];
    let tail=|q:f64|(((((C[0]*q+C[1])*q+C[2])*q+C[3])*q+C[4])*q+C[5])/((((D[0]*q+D[1])*q+D[2])*q+D[3])*q+1.0);
    let mut x=if p<0.02425{tail((-2.0*p.ln()).sqrt())}else if p>0.97575{-tail((-2.0*(1.0-p).ln()).sqrt())}else{let q=p-0.5;let r=q*q;(((((A[0]*r+A[1])*r+A[2])*r+A[3])*r+A[4])*r+A[5])*q/(((((B[0]*r+B[1])*r+B[2])*r+B[3])*r+B[4])*r+1.0)};
    for _ in 0..2{let e=if x>0.0{(1.0-p)-0.5*erfc(x/2f64.sqrt())}else{normal(x)-p};let e=if x>0.0{e}else{e};let u=e*(2.0*PI).sqrt()*(x*x/2.0).exp();x-=u/(1.0+x*u/2.0);}x
}
/// Where a rising function reaches `p`.
pub fn invert(p:f64,mut lo:f64,mut hi:f64,open:bool,f:&dyn Fn(f64)->f64)->f64{
    if open{let mut n=0;while f(hi)<p&&n<1000{lo=hi;hi*=2.0;n+=1;}}
    for _ in 0..400{let m=(lo+hi)/2.0;if m==lo||m==hi{break;}if f(m)<p{lo=m;}else{hi=m;}}(lo+hi)/2.0
}
pub fn t_cdf(t:f64,n:f64)->f64{let v=0.5*beta_i(n/2.0,0.5,n/(n+t*t));if t>0.0{1.0-v}else{v}}
/// The end of the t distribution to the right of t.
pub fn t_tail(t:f64,n:f64)->f64{let v=0.5*beta_i(n/2.0,0.5,n/(n+t*t));if t>=0.0{v}else{1.0-v}}
pub fn t_inv(p:f64,n:f64)->f64{if p==0.5{return 0.0;}let q=p.min(1.0-p);let t=invert(1.0-q,0.0,10.0,true,&|t|1.0-t_tail(t,n));let t=if q<1e-6{let mut lo=0.0;let mut hi=10.0;while t_tail(hi,n)>q&&hi<1e300{hi*=2.0;}for _ in 0..400{let m=(lo+hi)/2.0;if m==lo||m==hi{break;}if t_tail(m,n)>q{lo=m;}else{hi=m;}}(lo+hi)/2.0}else{t};if p<0.5{-t}else{t}}
pub fn f_cdf(x:f64,a:f64,b:f64)->f64{if x<=0.0{0.0}else{beta_i(a/2.0,b/2.0,a*x/(a*x+b))}}
pub fn f_tail(x:f64,a:f64,b:f64)->f64{if x<=0.0{1.0}else{beta_i(b/2.0,a/2.0,b/(a*x+b))}}
/// The place where a falling function goes below `p`.
pub fn invert_down(p:f64,f:&dyn Fn(f64)->f64)->f64{let mut lo=0.0;let mut hi=1.0;let mut n=0;while f(hi)>p&&n<1000{lo=hi;hi*=2.0;n+=1;}for _ in 0..400{let m=(lo+hi)/2.0;if m==lo||m==hi{break;}if f(m)>p{lo=m;}else{hi=m;}}(lo+hi)/2.0}
pub fn ln_choose(n:f64,k:f64)->f64{ln_gamma(n+1.0)-ln_gamma(k+1.0)-ln_gamma(n-k+1.0)}
pub fn binom(k:f64,n:f64,p:f64)->f64{if p==0.0{return (k==0.0) as u8 as f64;}if p==1.0{return (k==n) as u8 as f64;}(ln_choose(n,k)+k*p.ln()+(n-k)*(-p).ln_1p()).exp()}
