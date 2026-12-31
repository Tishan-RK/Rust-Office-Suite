//! Numbers as people see them: format codes of spreadsheets, dates, and what a
//! typed entry means.
use std::fmt::Write;
/// Days since the end of 1899. Spreadsheets count a 29 February 1900 that never was.
pub fn serial(y:i64,m:i64,d:i64)->f64{let n=days(y,m,d);(if n<61{n-1}else{n}) as f64}
fn days(y:i64,m:i64,d:i64)->i64{let m0=m-1;let y=y+m0.div_euclid(12);let m=m0.rem_euclid(12)+1;let y2=if m<=2{y-1}else{y};let era=y2.div_euclid(400);let yoe=y2.rem_euclid(400);let doy=(153*(if m>2{m-3}else{m+9})+2)/5;era*146097+yoe*365+yoe/4-yoe/100+doy+d-1-719468+25569}
/// Year, month and day of a serial number.
pub fn ymd(v:f64)->(i64,i64,i64){let n=v.floor() as i64;if n==60{return (1900,2,29);}if n==0{return (1900,1,0);}let z=(if n<60{n+1}else{n})-25569+719468;let era=z.div_euclid(146097);let doe=z.rem_euclid(146097);let yoe=(doe-doe/1460+doe/36524-doe/146096)/365;let doy=doe-(365*yoe+yoe/4-yoe/100);let mp=(5*doy+2)/153;let m=if mp<10{mp+3}else{mp-9};(yoe+era*400+(m<=2) as i64,m,doy-(153*mp+2)/5+1)}
pub fn month_days(y:i64,m:i64)->i64{days(y,m+1,1)-days(y,m,1)}
/// Date and time now, in local time.
pub fn now()->f64{use windows_sys::Win32::{Foundation::SYSTEMTIME,System::SystemInformation::GetLocalTime};let mut t:SYSTEMTIME=unsafe{std::mem::zeroed()};unsafe{GetLocalTime(&mut t);}serial(t.wYear as i64,t.wMonth as i64,t.wDay as i64)+(t.wHour as f64*3600.0+t.wMinute as f64*60.0+t.wSecond as f64+t.wMilliseconds as f64/1000.0)/86400.0}
fn locale(id:u32,what:u32)->Option<String>{use windows_sys::Win32::Globalization::GetLocaleInfoW;let mut b=[0u16;80];let n=unsafe{GetLocaleInfoW(id,what,b.as_mut_ptr(),80)};(n>1).then(||String::from_utf16_lossy(&b[..n as usize-1]))}
/// The short date of this computer as a format code.
pub fn short_date()->&'static str{static S:std::sync::OnceLock<String>=std::sync::OnceLock::new();S.get_or_init(||if cfg!(test){"m/d/yyyy".into()}else{locale(0x400,0x1f).map(|s|s.to_lowercase().replace('\'',"\"")).filter(|s|s.contains('y')&&s.contains('m')&&s.contains('d')).unwrap_or("m/d/yyyy".into())})}
/// 0 month first, 1 day first, 2 year first.
fn order()->u8{let s=short_date();let p=|c:char|s.find(c).unwrap_or(9);if p('y')<p('m')&&p('y')<p('d'){2}else if p('d')<p('m'){1}else{0}}
const MONTHS:[&str;12]=["January","February","March","April","May","June","July","August","September","October","November","December"];
const DAYS:[&str;7]=["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"];
fn month_name(lang:u32,m:i64,short:bool)->String{let i=(m.clamp(1,12)-1) as usize;if lang>0&&lang!=0x409&&let Some(s)=locale(lang,if short{0x44}else{0x38}+i as u32){return s;}if short{MONTHS[i][..3].into()}else{MONTHS[i].into()}}
fn day_name(lang:u32,d:usize,short:bool)->String{if lang>0&&lang!=0x409&&let Some(s)=locale(lang,if short{0x31}else{0x2a}+(d as u32+6)%7){return s;}if short{DAYS[d][..3].into()}else{DAYS[d].into()}}

#[derive(Clone,Debug,PartialEq)]enum T{Lit(String),Skip(char),Fill(char),Digit(char),Dot,Comma,Percent,Exp(bool),Slash,General,At,Y(usize),M(usize),Min(usize),D(usize),H(usize),S(usize),Sub(usize),Ampm(bool),Total(char,usize)}
#[derive(Clone,Debug)]struct Part{t:Vec<T>,color:Option<u32>,when:Option<(u8,f64)>,lang:u32,date:bool}
#[derive(Clone,Debug)]pub struct Code{parts:Vec<Part>}
const COLORS:[(&str,u32);8]=[("black",0),("blue",0x0000ff),("cyan",0x00ffff),("green",0x00ff00),("magenta",0xff00ff),("red",0xff0000),("white",0xffffff),("yellow",0xffff00)];
fn indexed(n:usize)->u32{const C:[u32;56]=[0,0xffffff,0xff0000,0x00ff00,0x0000ff,0xffff00,0xff00ff,0x00ffff,0x800000,0x008000,0x000080,0x808000,0x800080,0x008080,0xc0c0c0,0x808080,0x9999ff,0x993366,0xffffcc,0xccffff,0x660066,0xff8080,0x0066cc,0xccccff,0x000080,0xff00ff,0xffff00,0x00ffff,0x800080,0x800000,0x008080,0x0000ff,0x00ccff,0xccffff,0xccffcc,0xffff99,0x99ccff,0xff99cc,0xcc99ff,0xffcc99,0x3366ff,0x33cccc,0x99cc00,0xffcc00,0xff9900,0xff6600,0x666699,0x969696,0x003366,0x339966,0x003300,0x333300,0x993300,0x993366,0x333399,0x333333];C[n.saturating_sub(1).min(55)]}
/// The colour with this number in the old palette of 64.
pub fn palette(n:usize)->u32{if n<8{indexed(n+1)}else{indexed(n-7)}}
fn part(s:&str)->Part{
    let c:Vec<char>=s.chars().collect();let mut p=Part{t:vec![],color:None,when:None,lang:0,date:false};let lit=|t:&mut Vec<T>,s:&str|{if let Some(T::Lit(l))=t.last_mut(){l.push_str(s);}else{t.push(T::Lit(s.into()));}};let run=|i:usize|c[i..].iter().take_while(|x|x.eq_ignore_ascii_case(&c[i])).count();let mut i=0;
    while i<c.len(){let k=c[i];match k{
        '"'=>{let mut w=String::new();i+=1;while i<c.len()&&c[i]!='"'{w.push(c[i]);i+=1;}lit(&mut p.t,&w);i+=1;},'\\'=>{if i+1<c.len(){lit(&mut p.t,&c[i+1].to_string());}i+=2;},'_'=>{if i+1<c.len(){p.t.push(T::Skip(c[i+1]));}i+=2;},'*'=>{if i+1<c.len(){p.t.push(T::Fill(c[i+1]));}i+=2;},
        '['=>{let end=c[i..].iter().position(|x|*x==']').map_or(c.len(),|n|i+n);let w:String=c[i+1..end].iter().collect();let l=w.to_lowercase();
            if let Some(v)=l.strip_prefix('$'){let (sign,lang)=v.rsplit_once('-').map_or((v,""),|x|x);let raw:String=w[1..].chars().take(sign.chars().count()).collect();p.lang=u32::from_str_radix(lang.trim_end_matches(",1"),16).unwrap_or(0)&0xffff;lit(&mut p.t,&raw);if matches!(lang,"f800"){let l=std::mem::take(&mut p.t);p=part("dddd, mmmm d, yyyy");p.t.splice(0..0,l);return p;}if lang=="f400"{let l=std::mem::take(&mut p.t);p=part("h:mm:ss AM/PM");p.t.splice(0..0,l);return p;}}
            else if let Some(x)=COLORS.iter().find(|x|x.0==l){p.color=Some(x.1);}else if let Some(n)=l.strip_prefix("color").and_then(|n|n.trim().parse::<usize>().ok()){p.color=Some(indexed(n));}
            else if l.starts_with(['<','>','=']){let n=l.find(|x:char|!"<>=".contains(x)).unwrap_or(l.len());let op=match &l[..n]{"<"=>0,"<="=>1,">"=>2,">="=>3,"="=>4,_=>5};p.when=l[n..].trim().parse().ok().map(|v|(op,v));}
            else if !l.is_empty()&&["h","m","s"].iter().any(|x|l.chars().all(|c|c==x.chars().next().unwrap())){p.date=true;p.t.push(T::Total(l.chars().next().unwrap(),l.len()));}
            i=end+1;},
        '0'|'#'|'?'=>{p.t.push(T::Digit(k));i+=1;},'.'=>{if matches!(p.t.iter().rev().find(|t|!matches!(t,T::Lit(_))),Some(T::S(_)|T::Total('s',_)))&&c.get(i+1)==Some(&'0'){let n=c[i+1..].iter().take_while(|x|**x=='0').count();p.t.push(T::Sub(n));i+=1+n;}else{p.t.push(T::Dot);i+=1;}},',' =>{p.t.push(T::Comma);i+=1;},'%'=>{p.t.push(T::Percent);i+=1;},'@'=>{p.t.push(T::At);i+=1;},'/'=>{p.t.push(T::Slash);i+=1;},
        'E'|'e' if matches!(c.get(i+1),Some('+'|'-'))=>{p.t.push(T::Exp(c[i+1]=='+'));i+=2;},
        'y'|'Y'|'e'=>{let n=run(i);p.t.push(T::Y(if k=='e'{4}else{n}));p.date=true;i+=n;},'m'|'M'=>{let n=run(i);p.t.push(T::M(n));p.date=true;i+=n;},'d'|'D'=>{let n=run(i);p.t.push(T::D(n));p.date=true;i+=n;},'h'|'H'=>{let n=run(i);p.t.push(T::H(n));p.date=true;i+=n;},'s'|'S'=>{let n=run(i);p.t.push(T::S(n));p.date=true;i+=n;},
        'A'|'a' if c[i..].iter().take(5).collect::<String>().eq_ignore_ascii_case("am/pm")=>{p.t.push(T::Ampm(true));p.date=true;i+=5;},'A'|'a' if c[i..].iter().take(3).collect::<String>().eq_ignore_ascii_case("a/p")=>{p.t.push(T::Ampm(false));p.date=true;i+=3;},
        'G'|'g' if c[i..].iter().take(7).collect::<String>().eq_ignore_ascii_case("general")=>{p.t.push(T::General);i+=7;},'g'|'G'=>{i+=run(i);},
        _=>{lit(&mut p.t,&k.to_string());i+=1;}
    }}
    // An m beside hours or seconds means minutes.
    if p.date{for i in 0..p.t.len(){if let T::M(n)=p.t[i]{let time=|t:&&T|matches!(t,T::Y(_)|T::M(_)|T::D(_)|T::H(_)|T::S(_)|T::Total(..)|T::Min(_));let before=p.t[..i].iter().rev().find(time);let after=p.t[i+1..].iter().find(time);if n<3&&(matches!(before,Some(T::H(_)|T::Total('h',_)))||matches!(after,Some(T::S(_)|T::Total('s',_)))){p.t[i]=T::Min(n);}}}
        for t in &mut p.t{match t{T::Slash=>*t=T::Lit("/".into()),T::Dot=>*t=T::Lit(".".into()),T::Comma=>*t=T::Lit(",".into()),_=>{}}}}
    p
}
/// Read a code. Codes are used again and again, so they are remembered.
pub fn code(s:&str)->std::rc::Rc<Code>{
    thread_local!{static KNOWN:std::cell::RefCell<std::collections::HashMap<String,std::rc::Rc<Code>>> =Default::default();}
    KNOWN.with(|k|{let mut k=k.borrow_mut();if let Some(c)=k.get(s){return c.clone();}let use_=if s=="m/d/yyyy"{short_date()}else if s=="m/d/yyyy h:mm"{&format!("{} h:mm",short_date())}else{s};let mut v=vec![String::new()];let mut q=false;let mut b=false;let mut it=use_.chars();
        while let Some(c)=it.next(){match c{'\\'|'_'|'*' if !q&&!b=>{let l=v.last_mut().unwrap();l.push(c);if let Some(n)=it.next(){l.push(n);}continue;},'"' if !b=>q=!q,'[' if !q=>b=true,']' if !q=>b=false,';' if !q&&!b=>{v.push(String::new());continue;},_=>{}}v.last_mut().unwrap().push(c);}
        v.truncate(4);let c=std::rc::Rc::new(Code{parts:v.iter().map(|s|part(s)).collect()});if k.len()>4000{k.clear();}k.insert(s.into(),c.clone());c})
}
/// What a cell shows.
#[derive(Clone,Debug,Default,PartialEq)]pub struct Shown{pub text:String,pub color:Option<u32>,/// Where a letter is repeated to fill the cell.
    pub fill:Option<(usize,char)>}
/// Up to `n` digits that matter, the way General shows them.
pub fn general(v:f64,n:usize)->String{
    if v==0.0{return "0".into();}if !v.is_finite(){return "#NUM!".into();}let a=v.abs();let s=format!("{:.*e}",n-1,a);let (m,e)=s.split_once('e').unwrap();let e:i32=e.parse().unwrap();let neg=if v<0.0{"-"}else{""};let trim=|s:&str|if s.contains('.'){s.trim_end_matches('0').trim_end_matches('.').to_owned()}else{s.to_owned()};
    if e< -9||e>=(n as i32)+if n>11{5}else{0}||a<1e-4&&trim(m).len()as i32-e>n as i32+4{let m=trim(&if n<=11{let d=n.saturating_sub(6);let t=format!("{:.*e}",d,a);let (m,e2)=t.split_once('e').unwrap();if e2.parse::<i32>()!=Ok(e){return general(v,n+1);}m.to_owned()}else{m.to_owned()});return format!("{neg}{m}E{}{:02}",if e<0{'-'}else{'+'},e.abs());}
    let digits:String=m.chars().filter(|c|*c!='.').collect();if e>=0{let e=e as usize;if e+1>=digits.len(){return format!("{neg}{digits}{}","0".repeat(e+1-digits.len()));}return format!("{neg}{}",trim(&format!("{}.{}",&digits[..e+1],&digits[e+1..])));}
    let dec=(n as i32-1-e).min(if n<=11{n as i32-2}else{30}).max(0) as usize;trim(&format!("{v:.dec$}"))
}
/// The number as text, as formulas join it.
pub fn plain(v:f64)->String{general(v,15)}
impl Code{
    pub fn is_general(&self)->bool{self.parts.len()==1&&self.parts[0].t==[T::General]}
    pub fn is_date(&self)->bool{self.parts[0].date}
    pub fn is_text(&self)->bool{self.parts.len()==1&&self.parts[0].t==[T::At]}
    pub fn percent(&self)->bool{self.parts[0].t.contains(&T::Percent)}
    pub fn text(&self,s:&str)->Shown{
        let p=if self.parts.len()==4{&self.parts[3]}else if self.parts.last().is_some_and(|p|p.t.contains(&T::At)){self.parts.last().unwrap()}else{return Shown{text:s.into(),..Shown::default()}};
        let mut o=Shown{color:p.color,..Shown::default()};for t in &p.t{match t{T::At|T::General=>o.text+=s,T::Lit(l)=>o.text+=l,T::Skip(_)=>o.text.push(' '),T::Fill(c)=>o.fill=Some((o.text.len(),*c)),_=>{}}}o
    }
    /// `wide` is the number of digits a General number may take.
    pub fn number(&self,v:f64,wide:usize)->Shown{
        if !v.is_finite(){return Shown{text:"#NUM!".into(),..Shown::default()};}
        let n=self.parts.len();let has=self.parts.iter().any(|p|p.when.is_some());let fits=|p:&Part|p.when.is_none_or(|(op,x)|match op{0=>v<x,1=>v<=x,2=>v>x,3=>v>=x,4=>v==x,_=>v!=x});
        let (i,abs)=if has{let i=self.parts.iter().take(3).position(fits).unwrap_or(usize::MAX);if i==usize::MAX{return Shown{text:"#######".into(),..Shown::default()};}let abs=self.parts[i].when.is_some_and(|w|w.0<2&&w.1<=0.0)||i==1&&self.parts[0].when.is_none_or(|w|matches!(w.0,2|3)&&w.1>=0.0);(i,abs)}else if n==1||v>0.0{(0,false)}else if v<0.0{(1,true)}else if n>2{(2,false)}else{(0,false)};
        let p=&self.parts[i];let v=if abs{v.abs()}else{v};let mut o=if p.date{date(p,v)}else{digits(p,v,wide)};if abs&&n>=2&&i==1&&!o.text.chars().any(|c|c.is_ascii_digit()&&c!='0'){let r=if n>2{&self.parts[2]}else{&self.parts[0]};if !has&&!p.date&&!p.t.is_empty()&&p.t.iter().any(|t|matches!(t,T::Digit(_)))&&!r.date&&n<=2{o=digits(r,0.0,wide);}}o.color=p.color;o
    }
}
fn date(p:&Part,v:f64)->Shown{
    if v<0.0||v>=2958466.0{return Shown{text:"########".into(),..Shown::default()};}
    let sub=p.t.iter().find_map(|t|if let T::Sub(n)=t{Some(*n)}else{None}).unwrap_or(0);let unit=10f64.powi(sub as i32);let whole=(v*86400.0*unit).round()/unit;let day=(whole/86400.0).floor();let rest=whole-day*86400.0;let (y,m,d)=ymd(day);let h=(rest/3600.0).floor() as i64;let mi=((rest-h as f64*3600.0)/60.0).floor() as i64;let s=rest-h as f64*3600.0-mi as f64*60.0;let half=p.t.iter().any(|t|matches!(t,T::Ampm(_)));
    let mut o=Shown::default();let two=|v:i64,n:usize|if n>1{format!("{v:02}")}else{v.to_string()};
    for t in &p.t{match t{T::Lit(l)=>o.text+=l,T::Skip(_)=>o.text.push(' '),T::Fill(c)=>o.fill=Some((o.text.len(),*c)),T::Y(n)=>o.text+=&if *n<3{format!("{:02}",y%100)}else{format!("{y:04}")},T::M(n)=>o.text+=&match n{1|2=>two(m,*n),3=>month_name(p.lang,m,true),4=>month_name(p.lang,m,false),_=>month_name(p.lang,m,false).chars().take(1).collect()},T::D(n)=>{let w=((day as i64+6).rem_euclid(7)) as usize;o.text+=&match n{1|2=>two(d,*n),3=>day_name(p.lang,w,true),_=>day_name(p.lang,w,false)}},
        T::H(n)=>o.text+=&two(if half{(h+11)%12+1}else{h},*n),T::Min(n)=>o.text+=&two(mi,*n),T::S(n)=>o.text+=&two(s.floor() as i64,*n),T::Sub(n)=>{let _=write!(o.text,".{:0w$}",((s-s.floor())*unit).round() as i64,w=*n);},T::Ampm(full)=>o.text+=match (full,h<12){(true,true)=>"AM",(true,false)=>"PM",(false,true)=>"A",_=>"P"},
        T::Total(c,n)=>{let x=match c{'h'=>(whole/3600.0).floor(),'m'=>(whole/60.0).floor(),_=>whole.floor()} as i64;let _=write!(o.text,"{x:0w$}",w=*n);},T::General|T::At=>o.text+=&plain(v),T::Digit(c)=>if *c=='0'{o.text.push('0')},_=>{}}}
    o
}
/// A decimal number rounded half away from zero, as people expect it.
pub fn fixed(v:f64,dec:usize)->String{let a=v.abs();if a>=1e15{return format!("{v:.dec$}");}let s=format!("{:.*}",dec,round_to(v,dec as i32));if s.trim_start_matches('-').chars().all(|c|c=='0'||c=='.'){s.trim_start_matches('-').into()}else{s}}
pub fn round_to(v:f64,n:i32)->f64{if v==0.0||!v.is_finite()||n>300{return v;}let a=v.abs();let mag=a.log10().floor() as i32;if n+mag>15{return v;}
    // The number is taken as its 15 digits, so that 1.005 counts as exactly that.
    let s=format!("{a:.14e}");let (m,e)=s.split_once('e').unwrap();let e:i32=e.parse().unwrap();let mut d:Vec<u8>=m.bytes().filter(|b|*b!=b'.').map(|b|b-b'0').collect();let keep=e+1+n;if keep<0{return 0.0;}let keep=keep as usize;if keep>=d.len(){return v;}let up=d[keep]>=5;d.truncate(keep);let mut e=e;if up{let mut i=d.len();loop{if i==0{d.insert(0,1);e+=1;break;}i-=1;if d[i]==9{d[i]=0;}else{d[i]+=1;break;}}}if d.is_empty(){return 0.0;}
    let t:String=d.iter().map(|x|(x+b'0') as char).collect();let r:f64=format!("{}e{}",t,e-(d.len() as i32-1)).parse().unwrap_or(a);if v<0.0{-r}else{r}}
fn digits(p:&Part,v:f64,wide:usize)->Shown{
    let mut o=Shown::default();let neg=v<0.0;let mut a=v.abs();
    if p.t.contains(&T::General){if neg{o.text.push('-');}for t in &p.t{match t{T::General=>o.text+=&general(a,wide.clamp(2,15)),T::Lit(l)=>o.text+=l,T::Skip(_)=>o.text.push(' '),T::Fill(c)=>o.fill=Some((o.text.len(),*c)),T::Percent=>o.text.push('%'),_=>{}}}return o;}
    if !p.t.iter().any(|t|matches!(t,T::Digit(_))){if neg&&!p.t.is_empty(){o.text.push('-');}for t in &p.t{match t{T::Lit(l)=>o.text+=l,T::Skip(_)=>o.text.push(' '),T::Fill(c)=>o.fill=Some((o.text.len(),*c)),T::Percent=>o.text.push('%'),T::At=>o.text+=&plain(a),T::Dot=>o.text.push('.'),T::Comma=>o.text.push(','),T::Slash=>o.text.push('/'),_=>{}}}return o;}
    for t in &p.t{if *t==T::Percent{a*=100.0;}}
    let at=|f:&dyn Fn(&T)->bool|p.t.iter().position(f);let digit=|t:&T|matches!(t,T::Digit(_));
    // Fractions: a whole part, a numerator and a denominator.
    if let Some(sl)=at(&|t|*t==T::Slash)&&p.t[..sl].iter().any(digit){
        let mut n0=sl;while n0>0&&!digit(&p.t[n0-1]){n0-=1;}while n0>0&&digit(&p.t[n0-1]){n0-=1;}let whole=p.t[..n0].iter().any(digit);let given:String=p.t[sl+1..].iter().map_while(|t|match t{T::Lit(l) if l.trim().chars().all(|c|c.is_ascii_digit())=>Some(l.trim().to_owned()),T::Digit('0')=>Some("0".into()),T::Digit(_)=>None,_=>None}).collect();let places=p.t[sl+1..].iter().filter(|t|digit(t)).count().clamp(1,4);
        let (int,frac)=if whole{(a.floor(),a-a.floor())}else{(0.0,a)};let (mut num,mut den)=if let Ok(d)=given.parse::<i64>()&&d>0{((frac*d as f64).round() as i64,d)}else{let max=10i64.pow(places as u32)-1;let mut best=(0i64,1i64,f64::MAX);for d in 1..=max{let n=(frac*d as f64).round() as i64;let e=(frac-n as f64/d as f64).abs();if e<best.2-1e-12{best=(n,d,e);if e<1e-12{break;}}}(best.0,best.1)};let mut int=int as i64;if whole&&num==den{int+=1;num=0;den=1;}
        if neg&&(int!=0||num!=0){o.text.push('-');}let blank=whole&&num==0;let mut first=true;let mut bottom=false;let mut topped=false;
        for (i,t) in p.t.iter().enumerate(){match t{T::Digit(c) if i<n0=>{if first{first=false;if int!=0||num==0||*c=='0'{o.text+=&int.to_string();}else if *c=='?'{o.text.push(' ');}}},T::Digit(_) if i<sl=>{if !topped{topped=true;let w=p.t[n0..sl].iter().filter(|t|matches!(t,T::Digit('?'|'0'))).count();let s=if blank{String::new()}else{num.to_string()};o.text+=&format!("{s:>w$}");}},T::Slash=>o.text.push(if blank{' '}else{'/'}),T::Digit(_)=>{if !bottom{bottom=true;let w=p.t[sl..].iter().filter(|t|matches!(t,T::Digit('?'|'0'))).count();let s=if blank{String::new()}else{den.to_string()};o.text+=&format!("{s:<w$}");}},T::Lit(l) if i>sl&&!bottom&&!given.is_empty()&&l.trim().chars().all(|c|c.is_ascii_digit())=>{bottom=true;o.text+=&if blank{" ".repeat(l.len())}else{l.clone()};},T::Lit(l)=>o.text+=l,T::Skip(_)=>o.text.push(' '),T::Fill(c)=>o.fill=Some((o.text.len(),*c)),T::Percent=>o.text.push('%'),_=>{}}}
        return o;
    }
    let exp=at(&|t|matches!(t,T::Exp(_)));let end=exp.unwrap_or(p.t.len());let dot=p.t[..end].iter().position(|t|*t==T::Dot).unwrap_or(end);let last=p.t[..end].iter().rposition(|t|digit(t)).unwrap_or(0);
    // Commas after the last digit divide by a thousand, others group.
    let edge=p.t[..dot].iter().rposition(|t|digit(t));let tail=|i:usize|p.t[i+1..].iter().take_while(|t|**t==T::Comma).count();let scale=if exp.is_some(){0}else{edge.map_or(0,|e|tail(e))+if last>dot{tail(last)}else if dot<end{tail(dot)}else{0}};let first=p.t[..dot].iter().position(|t|digit(t));let group=first.zip(edge).is_some_and(|(a,b)|(a..b).any(|i|digit(&p.t[i])&&p.t[i+1]==T::Comma&&p.t[i+1..].iter().find(|t|**t!=T::Comma).is_some_and(digit)));a/=1000f64.powi(scale as i32);
    let ints:Vec<char>=p.t[..dot].iter().filter_map(|t|if let T::Digit(c)=t{Some(*c)}else{None}).collect();let decs:Vec<char>=p.t[dot..end].iter().filter_map(|t|if let T::Digit(c)=t{Some(*c)}else{None}).collect();
    let mut power=0i32;if exp.is_some()&&a>0.0{let w=ints.len().max(1) as i32;let e=a.log10().floor() as i32;power=if w>1{e.div_euclid(w)*w}else{e};let m=a/10f64.powi(power);let r=round_to(m,decs.len() as i32);if r>=10f64.powi(w){power+=w;}a/=10f64.powi(power);}
    let s=fixed(a,decs.len());let (int,frac)=s.split_once('.').unwrap_or((&s,""));let int=if int=="0"{""}else{int};let mut frac:Vec<char>=frac.chars().collect();for i in (0..decs.len()).rev(){if decs[i]!='0'&&frac[i]=='0'{frac[i]=if decs[i]=='?'{' '}else{'\0'};}else{break;}}
    let zero=int.is_empty()&&frac.iter().all(|c|matches!(c,'0'|' '|'\0'));if neg&&(!zero||exp.is_some()){o.text.push('-');}
    let need=ints.len();let digits:Vec<char>=int.chars().collect();let extra=digits.len().saturating_sub(need);let mut seen=0;let mut dec=0;let mut epos=false;
    let total=digits.len().max(ints.iter().position(|c|*c=='0').map_or(0,|i|need-i));let put=|o:&mut String,c:char,left:usize|{o.push(c);if group&&left>0&&left%3==0{o.push(',');}};
    let edigits:usize=exp.map_or(0,|e|p.t[e..].iter().filter(|t|digit(t)).count());if ints.is_empty()&&!digits.is_empty()&&dot==0{o.text.extend(digits.iter());}
    for (i,t) in p.t.iter().enumerate(){match t{
        T::Digit(c) if i<dot=>{if seen==0{for (k,d) in digits[..extra].iter().enumerate(){put(&mut o.text,*d,digits.len()-1-k);}}let left=need-1-seen;let have=digits.len()>left;if have{let k=digits.len()-1-left;put(&mut o.text,digits[k],left);}else if *c=='0'{put(&mut o.text,'0',left);}else if *c=='?'{o.text.push(' ');if group&&left>0&&left%3==0&&total<=left{o.text.push(' ');}}else if total>left{put(&mut o.text,'0',left);}seen+=1;},
        T::Digit(_) if i<end=>{let c=frac[dec];if c!='\0'{o.text.push(c);}dec+=1;},T::Dot if i==dot=>{if need==0{o.text.extend(digits.iter());}o.text.push('.');},
        T::Exp(plus)=>{o.text.push('E');if power<0{o.text.push('-');}else if *plus{o.text.push('+');}},T::Digit(_)=>{if !epos{epos=true;let _=write!(o.text,"{:0w$}",power.abs(),w=edigits);}},
        T::Lit(l)=>o.text+=l,T::Skip(_)=>o.text.push(' '),T::Fill(c)=>o.fill=Some((o.text.len(),*c)),T::Percent=>o.text.push('%'),T::At=>o.text+=&plain(v),T::Comma if i==0||matches!(p.t[i-1],T::Lit(_))=>o.text.push(','),_=>{}}}
    o
}
/// Letters that mean nothing in a code and have no quotes around them.
pub fn unclear(s:&str)->bool{let mut i=s.chars();while let Some(c)=i.next(){match c{'"'=>{i.by_ref().find(|c|*c=='"');},'['=>{i.by_ref().find(|c|*c==']');},'\\'|'_'|'*'=>{i.next();},'n'|'N'=>return !s.eq_ignore_ascii_case("general")&&!s.to_lowercase().contains("general"),_=>{}}}false}
/// Give a code more or fewer decimal places.
pub fn places(code:&str,more:bool,sample:f64)->String{
    if code.eq_ignore_ascii_case("general"){let s=general(sample.abs(),11);let n=s.split_once('.').map_or(0,|p|p.1.chars().take_while(|c|c.is_ascii_digit()).count());let n=if more{n+1}else{n.saturating_sub(1)};return if n==0{"0".into()}else{format!("0.{}","0".repeat(n))};}
    code.split(';').map(|s|{let c:Vec<char>=s.chars().collect();let mut q=false;let mut b=false;let mut last=None;let mut dot=None;let mut i=0;while i<c.len(){match c[i]{'"'=>q=!q,'\\'|'_'|'*' if !q=>{i+=2;continue;},'[' if !q=>b=true,']'=>b=false,'E'|'e' if !q&&!b=>break,'.' if !q&&!b=>dot=Some(i),'0'|'#'|'?' if !q&&!b=>last=Some(i),_=>{}}i+=1;}
        let Some(l)=last else{return s.to_owned()};let mut v=c.clone();if more{if dot.is_some(){v.insert(l+1,'0');}else{v.splice(l+1..l+1,['.','0']);}}else if let Some(d)=dot{if l>d{v.remove(l);if l==d+1{v.remove(d);}}}v.into_iter().collect()}).collect::<Vec<_>>().join(";")
}
/// What a typed entry means: a number with a fitting format, or nothing but text.
pub fn typed(s:&str)->Option<(f64,&'static str)>{
    let t=s.trim();if t.is_empty()||t.len()>60{return None;}let (neg,body)=if let Some(b)=t.strip_prefix('(').and_then(|b|b.strip_suffix(')')){(true,b)}else if let Some(b)=t.strip_prefix('-'){(true,b.trim_start())}else{(false,t.strip_prefix('+').unwrap_or(t))};let sign=if neg{-1.0}else{1.0};if body.starts_with(['-','+']){return None;}
    if let Some(p)=body.strip_suffix('%'){let v=number(p.trim_end())?;return Some((sign*v/100.0,if p.contains('.'){"0.00%"}else{"0%"}));}
    for (c,whole,cents) in [("$","$#,##0","$#,##0.00"),("\u{20ac}","[$\u{20ac}-2] #,##0","[$\u{20ac}-2] #,##0.00"),("\u{a3}","[$\u{a3}-809]#,##0","[$\u{a3}-809]#,##0.00"),("\u{a5}","[$\u{a5}-411]#,##0","[$\u{a5}-411]#,##0.00")]{if let Some(r)=body.strip_prefix(c).or_else(||body.strip_suffix(c)){let v=number(r.trim())?;return Some((sign*v,if r.contains('.'){cents}else{whole}));}}
    if let Some(v)=number(body){return Some((sign*v,if body.contains(['e','E']){"0.00E+00"}else if body.contains(','){if body.contains('.'){"#,##0.00"}else{"#,##0"}}else{"General"}));}
    if let Some((a,b))=body.split_once('/')&&let Some((w,n))=a.trim_end().split_once(' ')&&let (Ok(w),Ok(n),Ok(d))=(w.parse::<u32>(),n.trim().parse::<u32>(),b.trim().parse::<u32>())&&d>0{return Some((sign*(w as f64+n as f64/d as f64),if d>9{"# ??/??"}else{"# ?/?"}));}
    if neg{return None;}moment(body)
}
/// A plain number, with grouping commas in the right places.
fn number(s:&str)->Option<f64>{
    if s.is_empty()||!s.starts_with(|c:char|c.is_ascii_digit()||c=='.')||!s.chars().all(|c|c.is_ascii_digit()||matches!(c,'.'|','|'e'|'E'|'+'|'-')){return None;}
    let mut c=s.to_owned();if s.contains(','){let int=s.split(['.','e','E']).next().unwrap();let v:Vec<&str>=int.split(',').collect();if s[int.len()..].contains(',')||v[0].is_empty()||v[0].len()>3||v[1..].iter().any(|p|p.len()!=3){return None;}c=s.replace(',',"");}
    c.parse::<f64>().ok().filter(|v|v.is_finite())
}
fn clock(s:&str)->Option<(f64,&'static str)>{
    let l=s.trim().to_lowercase();let (body,half)=if let Some(b)=l.strip_suffix("am").or(l.strip_suffix(" a")){(b.trim_end().to_owned(),Some(0))}else if let Some(b)=l.strip_suffix("pm").or(l.strip_suffix(" p")){(b.trim_end().to_owned(),Some(12))}else{(l,None)};let v:Vec<&str>=body.split(':').collect();if v.len()>3||v.len()<2&&half.is_none(){return None;}
    let h:u32=v[0].parse().ok()?;let m:u32=v.get(1).map_or(Some(0),|x|x.parse().ok())?;let sec:f64=v.get(2).map_or(Some(0.0),|x|x.parse().ok().filter(|_|x.starts_with(|c:char|c.is_ascii_digit())))?;if m>59||sec>=60.0||half.is_some()&&!(1..=12).contains(&h)||h>9999{return None;}
    let h=match half{Some(p)=>h%12+p,None=>h};Some(((h as f64*3600.0+m as f64*60.0+sec)/86400.0,match (half.is_some(),v.len()>2,h>23){(true,true,_)=>"h:mm:ss AM/PM",(true,..)=>"h:mm AM/PM",(_,_,true)=>"[h]:mm:ss",(_,true,_)=>"h:mm:ss",_=>"h:mm"}))
}
fn month_of(s:&str)->Option<i64>{let l=s.trim_end_matches('.').to_lowercase();if l.len()<3{return None;}MONTHS.iter().position(|m|{let m=m.to_lowercase();m==l||m[..3]==l||l=="sept"&&m=="september"}).map(|i|i as i64+1)}
/// A date, a time, or both.
pub fn moment(s:&str)->Option<(f64,&'static str)>{
    if let Some(v)=clock(s){return Some(v);}
    if let Some(i)=s.char_indices().filter(|c|c.1==' '||c.1=='T').map(|c|c.0).find(|i|s[i+1..].contains(':'))&&let (Some(d),Some(t))=(day(s[..i].trim_end_matches(',')),clock(s[i+1..].trim())){if t.0<1.0{return Some((d.0+t.0,"m/d/yyyy h:mm"));}}
    day(s)
}
fn day(s:&str)->Option<(f64,&'static str)>{
    let parts:Vec<&str>=s.split(|c:char|matches!(c,'/'|'-'|'.'|' '|',')).filter(|p|!p.is_empty()).collect();if parts.len()<2||parts.len()>4{return None;}let year=|s:&str|->Option<i64>{let v:i64=s.parse().ok()?;Some(match s.len(){1|2=>if v<30{2000+v}else{1900+v},4 if v>=1900=>v,_=>return None})};let num=|s:&str|s.parse::<i64>().ok().filter(|_|s.len()<=2);
    let ok=|y:i64,m:i64,d:i64,f:&'static str|((1..=12).contains(&m)&&d>=1&&(d<=month_days(y,m)||(y,m,d)==(1900,2,29))).then(||(serial(y,m,d),f));let this=||ymd(now()).0;
    let names:Vec<Option<i64>>=parts.iter().map(|p|month_of(p)).collect();if let Some(i)=names.iter().position(|n|n.is_some()){let m=names[i].unwrap();return match (parts.len(),i){(2,0)=>if let Some(d)=num(parts[1]).filter(|d|*d<=month_days(this(),m)){ok(this(),m,d,"d-mmm")}else{ok(year(parts[1])?,m,1,"mmm-yy")},(2,1)=>ok(this(),m,num(parts[0])?,"d-mmm"),(3,1)=>ok(year(parts[2])?,m,num(parts[0])?,"d-mmm-yy"),(3,0)=>ok(year(parts[2])?,m,num(parts[1])?,"m/d/yyyy"),_=>None};}
    if s.contains([' ',',']){return None;}if s.contains('.')&&(parts.len()!=3||order()!=1){return None;}
    if parts.len()==3{if parts[0].len()==4{return ok(year(parts[0])?,num(parts[1])?,num(parts[2])?,"yyyy-mm-dd");}let (a,b,c)=(num(parts[0])?,num(parts[1])?,parts[2]);return match order(){1=>ok(year(c)?,b,a,"m/d/yyyy"),2=>ok(year(parts[0])?,b,num(c)?,"m/d/yyyy"),_=>ok(year(c)?,a,b,"m/d/yyyy")};}
    if parts.len()==2&&!s.contains('.'){let (a,b)=(num(parts[0])?,parts[1]);if let Some(b)=num(b){let (m,d)=if order()==1{(b,a)}else{(a,b)};if let Some(v)=ok(this(),m,d,"d-mmm"){return Some(v);}}if (1..=12).contains(&a){return ok(year(b)?,a,1,"mmm-yy");}}None
}
#[cfg(test)]mod tests{use super::*;
    #[test]fn codes_show_what_excel_shows(){
        for (v,c,w) in [(1234.5,"General","1234.5"),(0.1+0.2,"General","0.3"),(1.0/3.0,"General","0.333333333"),(123456789012.0,"General","1.23457E+11"),(12345678901.0,"General","12345678901"),(0.00001,"General","0.00001"),(1234.567,"0.00","1234.57"),(1234567.891,"#,##0.00","1,234,567.89"),(-5.0,"0;[Red](0)","(5)"),(0.0,"0.00;-0.00;\"nil\"","nil"),(0.256,"0.0%","25.6%"),(1234567.0,"0.0,,\"M\"","1.2M"),(1234567.0,"#,##0,","1,235"),(12345.0,"0.00E+00","1.23E+04"),(0.00012345,"0.00E+00","1.23E-04"),(12345.0,"##0.0E+0","12.3E+3"),(5.25,"# ?/?","5 1/4"),(0.5,"# ?/?"," 1/2"),(3.0,"# ?/?","3    "),(5551234.0,"[<=9999999]###-####;(###) ###-####","555-1234"),(2125551234.0,"[<=9999999]###-####;(###) ###-####","(212) 555-1234"),(1234.5,"$#,##0.00_);($#,##0.00)","$1,234.50 "),(-1234.5,"$#,##0.00_);($#,##0.00)","($1,234.50)"),(5.0,"000","005"),(1.5,"0.##","1.5"),(1.0,"0.##","1."),(1.005,"0.00","1.01"),(-0.001,"0.00","0.00"),(0.0,"#,##0;-#,##0;","") ,(12.0,"00000\\-0000","00000-0012"),(1234.0,"\"#\"0","#1234"),(45658.0,"yyyy-mm-dd","2025-01-01"),(45658.75,"d mmm yy h:mm AM/PM","1 Jan 25 6:00 PM"),(1.5,"[h]:mm:ss","36:00:00"),(0.5,"h:mm","12:00"),(45658.0,"dddd, mmmm d, yyyy","Wednesday, January 1, 2025"),(60.0,"m/d/yyyy","2/29/1900"),(1.0,"m/d/yyyy","1/1/1900"),(0.123456/86400.0,"ss.000","00.123"),(1e15,"General","1E+15"),(1e20,"0","100000000000000000000"),(7.0,"[=7]\"seven\";0","seven"),(1234.0,"?????0"," 1234".replace(' ',"  ").as_str())]{assert_eq!(code(c).number(v,11).text,w,"{v} {c}");}
        assert_eq!(code("0;0;0;\"<\"@\">\"").text("ab").text,"<ab>");assert_eq!(code("[Red]0;[Blue]0").number(-3.0,11),Shown{text:"3".into(),color:Some(0xff),fill:None});let a=code("_(\"$\"* #,##0.00_)").number(12.0,11);assert_eq!((a.text.as_str(),a.fill),(" $12.00 ",Some((2,' '))));
        assert_eq!(plain(1.0/3.0),"0.333333333333333");assert_eq!(plain(1e21),"1E+21");assert_eq!(plain(123456789012345680.0),"123456789012346000");
    }
    #[test]fn entries_are_understood(){
        for (s,v,f) in [("12",12.0,"General"),("1,234.5",1234.5,"#,##0.00"),("-7%",-0.07,"0%"),("$5",5.0,"$#,##0"),("($5.50)",-5.5,"$#,##0.00"),("1e3",1000.0,"0.00E+00"),("1 1/2",1.5,"# ?/?"),("1/2/2025",45659.0,"m/d/yyyy"),("2025-01-02",45659.0,"yyyy-mm-dd"),("2 Jan 2025",45659.0,"d-mmm-yy"),("10:30",0.4375,"h:mm"),("10:30 pm",0.9375,"h:mm AM/PM"),("2025-01-02 12:00",45659.5,"m/d/yyyy h:mm"),("Jan 2025",45658.0,"mmm-yy")]{let r=typed(s).unwrap_or_else(||panic!("{s}"));assert!((r.0-v).abs()<1e-9,"{s} {r:?}");assert_eq!(r.1,f,"{s}");}
        for s in ["","abc","1,23","12a","1-2-3-4-5","13/13/2025","1.2.3","--5","may","a/b"]{assert!(typed(s).is_none(),"{s}");}
        for d in [1.0,59.0,61.0,366.0,36526.0,45658.0,73050.0,2958465.0]{let (y,m,q)=ymd(d);assert_eq!(serial(y,m,q),d);}
        assert_eq!(places("0.00",true,0.0),"0.000");assert_eq!(places("0.0",false,0.0),"0");assert_eq!(places("$#,##0;($#,##0)",true,0.0),"$#,##0.0;($#,##0.0)");assert_eq!(places("General",true,1.5),"0.00");
        assert_eq!(round_to(2.5,0),3.0);assert_eq!(round_to(-2.5,0),-3.0);assert_eq!(round_to(1234.0,-2),1200.0);assert_eq!(round_to(1.005,2),1.01);assert_eq!(round_to(0.4,0),0.0);assert_eq!(round_to(9.99,1),10.0);
    }
}
