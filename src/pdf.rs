//! PDF files: reading (also damaged and protected ones), changing with undo, and writing.
use std::{collections::{BTreeMap,BTreeSet,HashMap},io::{Read,Write},ops::Range,sync::Arc};
pub type Out<T=()>=Result<T,String>;
#[derive(Clone,Debug,PartialEq)]pub enum Obj{Null,Bool(bool),Int(i64),Real(f64),Str(Arc<[u8]>),Name(Arc<str>),Array(Arc<Vec<Obj>>),Dict(Arc<Dict>),Stream(Arc<Stream>),Ref(u32)}
#[derive(Clone,Debug,PartialEq,Default)]pub struct Dict(pub Vec<(Arc<str>,Obj)>);
/// Bytes as they are in the file, still packed.
#[derive(Clone,Debug)]pub struct Data{all:Arc<Vec<u8>>,at:Range<usize>}
impl PartialEq for Data{fn eq(&self,o:&Self)->bool{Arc::ptr_eq(&self.all,&o.all)&&self.at==o.at||self.bytes()==o.bytes()}}
impl Data{pub fn new(v:Vec<u8>)->Self{let n=v.len();Self{all:Arc::new(v),at:0..n}}pub fn bytes(&self)->&[u8]{&self.all[self.at.clone()]}}
#[derive(Clone,Debug,PartialEq)]pub struct Stream{pub dict:Dict,pub data:Data}
static NULL:Obj=Obj::Null;
impl Obj{
    pub fn name(s:&str)->Self{Obj::Name(s.into())}pub fn str(b:&[u8])->Self{Obj::Str(b.into())}pub fn list(v:Vec<Obj>)->Self{Obj::Array(Arc::new(v))}pub fn dict(v:Vec<(&str,Obj)>)->Self{Obj::Dict(Arc::new(Dict(v.into_iter().map(|(k,v)|(k.into(),v)).collect())))}
    /// Text for people: Latin letters as they are, anything else in UTF-16.
    pub fn text(s:&str)->Self{if s.chars().all(|c|matches!(c,' '..='~'|'\n'|'\r'|'\t')){Obj::str(s.as_bytes())}else{let mut b=vec![0xfe,0xff];for u in s.encode_utf16(){b.extend(u.to_be_bytes());}Obj::str(&b)}}
    pub fn reals(v:&[f64])->Self{Obj::list(v.iter().map(|v|Obj::real(*v)).collect())}pub fn real(v:f64)->Self{let v=(v*100000.0).round()/100000.0;if v.fract()==0.0&&v.abs()<1e9{Obj::Int(v as i64)}else{Obj::Real(v)}}
    pub fn num(&self)->Option<f64>{match self{Obj::Int(i)=>Some(*i as f64),Obj::Real(r)=>Some(*r),_=>None}}pub fn int(&self)->Option<i64>{match self{Obj::Int(i)=>Some(*i),Obj::Real(r)=>Some(*r as i64),_=>None}}
    pub fn as_name(&self)->Option<&str>{if let Obj::Name(n)=self{Some(n)}else{None}}pub fn as_str(&self)->Option<&[u8]>{if let Obj::Str(s)=self{Some(s)}else{None}}pub fn as_ref(&self)->Option<u32>{if let Obj::Ref(n)=self{Some(*n)}else{None}}pub fn array(&self)->&[Obj]{if let Obj::Array(v)=self{v}else{&[]}}
    /// The entries of a dictionary, also those of a stream.
    pub fn entries(&self)->Option<&Dict>{match self{Obj::Dict(d)=>Some(d),Obj::Stream(s)=>Some(&s.dict),_=>None}}pub fn is_null(&self)->bool{matches!(self,Obj::Null)}
    pub fn at(&self,k:&str)->&Obj{self.entries().map_or(&NULL,|d|d.get(k))}
}
impl Dict{
    pub fn get(&self,k:&str)->&Obj{self.0.iter().find(|e|&*e.0==k).map_or(&NULL,|e|&e.1)}
    pub fn set(&mut self,k:&str,v:Obj){if v.is_null(){self.0.retain(|e|&*e.0!=k);}else if let Some(e)=self.0.iter_mut().find(|e|&*e.0==k){e.1=v;}else{self.0.push((k.into(),v));}}
}
/// Text of a string that people read.
pub fn string(b:&[u8])->String{if b.starts_with(&[0xfe,0xff]){String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c|u16::from_be_bytes([c[0],c[1]])).collect::<Vec<_>>())}else if b.starts_with(&[0xff,0xfe]){String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c|u16::from_le_bytes([c[0],c[1]])).collect::<Vec<_>>())}else if b.starts_with(&[0xef,0xbb,0xbf]){String::from_utf8_lossy(&b[3..]).into_owned()}else{b.iter().map(|c|match c{0x80..=0x9f=>['\u{2022}','\u{2020}','\u{2021}','\u{2026}','\u{2014}','\u{2013}','\u{192}','\u{2044}','\u{2039}','\u{203a}','\u{2212}','\u{2030}','\u{201e}','\u{201c}','\u{201d}','\u{2018}','\u{2019}','\u{201a}','\u{2122}','\u{fb01}','\u{fb02}','\u{141}','\u{152}','\u{160}','\u{178}','\u{17d}','\u{131}','\u{142}','\u{153}','\u{161}','\u{17e}','\u{fffd}'][*c as usize-0x80],0xa0=>'\u{20ac}',c=>*c as char}).collect()}}

// ---- reading words
fn blank(c:u8)->bool{matches!(c,0|9|10|12|13|32)}fn special(c:u8)->bool{matches!(c,b'('|b')'|b'<'|b'>'|b'['|b']'|b'{'|b'}'|b'/'|b'%')}
pub struct Lexer<'a>{pub b:&'a [u8],pub i:usize}
/// What stands next: a value, or a word that is none.
#[derive(Clone,Debug,PartialEq)]pub enum Token{Value(Obj),Word(Range<usize>)}
impl<'a> Lexer<'a>{
    pub fn new(b:&'a [u8],i:usize)->Self{Self{b,i}}
    pub fn skip(&mut self){while let Some(&c)=self.b.get(self.i){if blank(c){self.i+=1;}else if c==b'%'{while self.b.get(self.i).is_some_and(|c|!matches!(c,10|13)){self.i+=1;}}else{break;}}}
    fn word(&mut self)->Range<usize>{let s=self.i;while self.b.get(self.i).is_some_and(|c|!blank(*c)&&!special(*c)){self.i+=1;}if self.i==s{self.i+=1;}let e=self.i.min(self.b.len());s.min(e)..e}
    fn is(&self,t:&[u8])->bool{self.b.get(self.i..).is_some_and(|b|b.starts_with(t))}
    fn number(w:&[u8])->Option<Obj>{let t=std::str::from_utf8(w).ok()?;if t.is_empty()||!t.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'+'|b'-'|b'.')){return None;}if let Ok(i)=t.parse::<i64>(){return Some(Obj::Int(i));}if let Ok(r)=t.parse::<f64>(){return Some(Obj::Real(r));}
        // Some programs write --5 or 12.-3.
        let minus=t.starts_with('-');let t=t.trim_start_matches(['-','+']);let e=t.find(['-','+']).unwrap_or(t.len());let v=t[..e].parse::<f64>().unwrap_or(0.0);Some(Obj::Real(if minus{-v}else{v}))}
    fn text(&mut self)->Obj{let mut o=vec![];let mut deep=1;self.i+=1;while let Some(&c)=self.b.get(self.i){self.i+=1;match c{b'('=>{deep+=1;o.push(c);}b')'=>{deep-=1;if deep==0{break;}o.push(c);}b'\\'=>{let Some(&n)=self.b.get(self.i) else{break};self.i+=1;match n{b'n'=>o.push(10),b'r'=>o.push(13),b't'=>o.push(9),b'b'=>o.push(8),b'f'=>o.push(12),b'0'..=b'7'=>{let mut v=(n-b'0') as u32;for _ in 0..2{if let Some(&d @ b'0'..=b'7')=self.b.get(self.i){v=v*8+(d-b'0') as u32;self.i+=1;}else{break;}}o.push(v as u8);}13=>{if self.b.get(self.i)==Some(&10){self.i+=1;}}10=>{},n=>o.push(n)}}13=>{if self.b.get(self.i)==Some(&10){self.i+=1;}o.push(10);}c=>o.push(c)}}Obj::Str(o.into())}
    fn hex(&mut self)->Obj{self.i+=1;let mut o=vec![];let mut half=None;while let Some(&c)=self.b.get(self.i){self.i+=1;if c==b'>'{break;}if let Some(v)=(c as char).to_digit(16){match half.take(){None=>half=Some(v),Some(h)=>o.push((h*16+v) as u8)}}}if let Some(h)=half{o.push((h*16) as u8);}Obj::Str(o.into())}
    fn key(&mut self)->Arc<str>{self.i+=1;let s=self.i;while self.b.get(self.i).is_some_and(|c|!blank(*c)&&!special(*c)){self.i+=1;}let w=&self.b[s..self.i];if w.is_ascii()&&!w.contains(&b'#'){return std::str::from_utf8(w).unwrap().into();}let mut v=vec![];let mut i=0;while i<w.len(){if w[i]==b'#'&&let Some(h)=w.get(i+1..i+3).and_then(|h|std::str::from_utf8(h).ok()).and_then(|h|u8::from_str_radix(h,16).ok()){v.push(h);i+=3;}else{v.push(w[i]);i+=1;}}match String::from_utf8(v){Ok(s)=>s.into(),Err(e)=>e.into_bytes().iter().map(|c|*c as char).collect::<String>().into()}}
    /// `refs`: "12 0 R" is a reference; not so in the content of pages.
    pub fn next(&mut self,refs:bool,deep:usize)->Option<Token>{
        self.skip();let c=*self.b.get(self.i)?;let v=match c{
            b'('=>self.text(),b'/'=>Obj::Name(self.key()),b'<' if self.is(b"<<")=>{if deep>80{return None;}self.i+=2;let mut d=Dict::default();loop{self.skip();if self.is(b">>"){self.i+=2;break;}if self.i>=self.b.len(){break;}if self.b[self.i]!=b'/'{
                // Damaged: look for the next name.
                let from=self.i;if self.is(b"endobj")||self.is(b"stream"){break;}match self.next(refs,deep+1){Some(_) if self.i>from=>{},_=>self.i+=1}continue;}let k=self.key();self.skip();if self.is(b">>"){continue;}match self.next(refs,deep+1){Some(Token::Value(v))=>{if !d.0.iter().any(|e|e.0==k){d.0.push((k,v));}}Some(Token::Word(w))=>{if self.b[w.clone()].starts_with(b"endobj"){self.i=w.start;break;}}None=>break}}Obj::Dict(Arc::new(d))}
            b'<'=>self.hex(),b'['=>{if deep>80{return None;}self.i+=1;let mut v=vec![];loop{self.skip();match self.b.get(self.i){None=>break,Some(b']')=>{self.i+=1;break;}_=>{}}match self.next(refs,deep+1){Some(Token::Value(x))=>v.push(x),Some(Token::Word(w))=>{if self.b[w.clone()].starts_with(b"endobj"){self.i=w.start;break;}}None=>break}}Obj::list(v)}
            b')'|b'>'|b']'|b'{'|b'}'=>{self.i+=1;return Some(Token::Word(self.i-1..self.i));}
            _=>{let w=self.word();let t=&self.b[w.clone()];if let Some(n)=Self::number(t){if refs&&let Obj::Int(a)=n&&a>=0&&a<=u32::MAX as i64{let keep=self.i;self.skip();if self.b.get(self.i).is_some_and(|c|c.is_ascii_digit()){let g=self.word();if self.b[g].iter().all(|c|c.is_ascii_digit()){self.skip();if self.is(b"R")&&self.b.get(self.i+1).is_none_or(|c|blank(*c)||special(*c)){self.i+=1;return Some(Token::Value(Obj::Ref(a as u32)));}}}self.i=keep;}n}else{match t{b"true"=>Obj::Bool(true),b"false"=>Obj::Bool(false),b"null"=>Obj::Null,_=>return Some(Token::Word(w))}}}};
        Some(Token::Value(v))
    }
    fn whole(&mut self)->Option<u64>{self.skip();let w=self.word();std::str::from_utf8(&self.b[w]).ok()?.parse().ok()}
}
fn find(b:&[u8],t:&[u8],from:usize)->Option<usize>{b.get(from..)?.windows(t.len()).position(|w|w==t).map(|i|i+from)}
fn rfind(b:&[u8],t:&[u8])->Option<usize>{b.windows(t.len()).rposition(|w|w==t)}

// ---- packing
fn inflate(b:&[u8])->Option<Vec<u8>>{const MOST:u64=400<<20;let mut o=vec![];let r=flate2::read::ZlibDecoder::new(b).take(MOST).read_to_end(&mut o);if r.is_err()&&o.is_empty()&&!b.is_empty(){let _=flate2::read::DeflateDecoder::new(b.get(2..).unwrap_or(&[])).take(MOST).read_to_end(&mut o);if o.is_empty(){let _=flate2::read::DeflateDecoder::new(b).take(MOST).read_to_end(&mut o);}if o.is_empty(){return None;}}Some(o)}
pub fn deflate(b:&[u8])->Vec<u8>{let mut e=flate2::write::ZlibEncoder::new(vec![],flate2::Compression::default());let _=e.write_all(b);e.finish().unwrap_or_default()}
fn lzw(b:&[u8],early:bool)->Vec<u8>{let mut o:Vec<u8>=vec![];let mut table:Vec<(usize,usize)>=vec![];let (mut bits,mut have,mut width)=(0u32,0,9);let mut last:Option<(usize,usize)>=None;for c in b{bits=bits<<8|*c as u32;have+=8;while have>=width{let k=(bits>>(have-width)) as usize&((1<<width)-1);have-=width;if k==256{table.clear();width=9;last=None;continue;}if k==257||o.len()>400<<20{return o;}let at=o.len();if k<256{o.push(k as u8);}else if let Some(&(s,n))=table.get(k-258){for i in 0..n{let c=o[s+i];o.push(c);}}else if let Some((s,n))=last{for i in 0..n{let c=o[s+i];o.push(c);}let c=o[s];o.push(c);}else{return o;}
    if let Some((s,n))=last&&table.len()<4096-258{table.push((s,n+1));}last=Some((at,o.len()-at));let n=table.len()+258+early as usize+last.is_some() as usize-1;width=if n>=2047+1{12}else if n>=1023+1{11}else if n>=511+1{10}else{9};}}o}
fn ascii85(b:&[u8])->Vec<u8>{let mut o=vec![];let mut v=[0u32;5];let mut n=0;for &c in b{match c{b'~'=>break,b'z' if n==0=>o.extend([0;4]),b'!'..=b'u'=>{v[n]=(c-b'!') as u32;n+=1;if n==5{let x=v.iter().fold(0u32,|a,d|a.wrapping_mul(85).wrapping_add(*d));o.extend(x.to_be_bytes());n=0;}}_=>{}}}if n>1{v[n..].fill(84);let x=v.iter().fold(0u32,|a,d|a.wrapping_mul(85).wrapping_add(*d));o.extend(&x.to_be_bytes()[..n-1]);}o}
fn runs(b:&[u8])->Vec<u8>{let mut o=vec![];let mut i=0;while i<b.len(){let n=b[i] as usize;i+=1;if n<128{o.extend_from_slice(b.get(i..(i+n+1).min(b.len())).unwrap_or(&[]));i+=n+1;}else if n>128{if let Some(c)=b.get(i){o.extend(std::iter::repeat_n(*c,257-n));}i+=1;}else{break;}}o}
fn unpredict(b:Vec<u8>,p:&Obj)->Vec<u8>{let n=|k:&str,d:i64|p.at(k).int().unwrap_or(d).clamp(1,100_000) as usize;let kind=p.at("Predictor").int().unwrap_or(1);if kind<2{return b;}let (cols,colors,bits)=(n("Columns",1),n("Colors",1),n("BitsPerComponent",8));let px=(colors*bits).div_ceil(8);let line=(cols*colors*bits).div_ceil(8);
    if kind==2{let mut b=b;if bits==8{for r in b.chunks_mut(line){for i in px..r.len(){r[i]=r[i].wrapping_add(r[i-px]);}}}return b;}
    let mut o:Vec<u8>=Vec::with_capacity(b.len());for r in b.chunks(line+1){let f=r[0];let at=o.len();o.extend_from_slice(&r[1..]);o.resize(at+line,0);for i in 0..line{let a=if i>=px{o[at+i-px]}else{0} as i32;let u=if at>=line{o[at+i-line]}else{0} as i32;let c=if i>=px&&at>=line{o[at+i-line-px]}else{0} as i32;let add=match f{1=>a,2=>u,3=>(a+u)/2,4=>{let p=a+u-c;let (x,y,z)=((p-a).abs(),(p-u).abs(),(p-c).abs());if x<=y&&x<=z{a}else if y<=z{u}else{c}}_=>0};o[at+i]=o[at+i].wrapping_add(add as u8);}}o}

// ---- protection
mod lock{
    use windows_sys::Win32::Security::Cryptography::*;use std::ptr::{null,null_mut};
    pub fn hash(kind:u16,b:&[u8])->Vec<u8>{let (h,n)=match kind{5=>(BCRYPT_MD5_ALG_HANDLE,16),1=>(BCRYPT_SHA1_ALG_HANDLE,20),384=>(BCRYPT_SHA384_ALG_HANDLE,48),512=>(BCRYPT_SHA512_ALG_HANDLE,64),_=>(BCRYPT_SHA256_ALG_HANDLE,32)};let mut o=vec![0u8;n];unsafe{BCryptHash(h,null(),0,b.as_ptr(),b.len() as u32,o.as_mut_ptr(),n as u32);}o}
    /// AES with chained blocks, without filling up the last one.
    pub fn aes(key:&[u8],iv:Option<&[u8;16]>,b:&[u8],lock:bool)->Option<Vec<u8>>{unsafe{let mut k:BCRYPT_KEY_HANDLE=null_mut();if BCryptGenerateSymmetricKey(if iv.is_some(){BCRYPT_AES_CBC_ALG_HANDLE}else{BCRYPT_AES_ECB_ALG_HANDLE},&mut k,null_mut(),0,key.as_ptr(),key.len() as u32,0)!=0{return None;}let mut v=iv.copied();let (p,n)=v.as_mut().map_or((null_mut(),0),|v|(v.as_mut_ptr(),16));let mut o=vec![0u8;b.len()];let mut done=0u32;let f=if lock{BCryptEncrypt(k,b.as_ptr(),b.len() as u32,null(),p,n,o.as_mut_ptr(),o.len() as u32,&mut done,0)}else{BCryptDecrypt(k,b.as_ptr(),b.len() as u32,null(),p,n,o.as_mut_ptr(),o.len() as u32,&mut done,0)};BCryptDestroyKey(k);(f==0).then_some(o)}}
    pub fn rc4(key:&[u8],b:&[u8])->Vec<u8>{let mut s:[u8;256]=std::array::from_fn(|i|i as u8);let mut j=0u8;for i in 0..256{j=j.wrapping_add(s[i]).wrapping_add(key[i%key.len()]);s.swap(i,j as usize);}let (mut i,mut j)=(0u8,0u8);b.iter().map(|c|{i=i.wrapping_add(1);j=j.wrapping_add(s[i as usize]);s.swap(i as usize,j as usize);c^s[s[i as usize].wrapping_add(s[j as usize]) as usize]}).collect()}
}
pub use lock::hash;
const PAD:[u8;32]=[0x28,0xbf,0x4e,0x5e,0x4e,0x75,0x8a,0x41,0x64,0x00,0x4e,0x56,0xff,0xfa,0x01,0x08,0x2e,0x2e,0x00,0xb6,0xd0,0x68,0x3e,0x80,0x2f,0x0c,0xa9,0xfe,0x64,0x53,0x69,0x7a];
/// What the author lets others do.
#[derive(Clone,Copy,Debug,PartialEq)]pub struct Rights{pub print:bool,pub change:bool,pub copy:bool,pub notes:bool,pub fill:bool}
pub const ALL:Rights=Rights{print:true,change:true,copy:true,notes:true,fill:true};
#[derive(Clone,Copy,Debug,PartialEq)]enum Way{Plain,Rc4,Aes,Aes256}
#[derive(Clone,Debug)]struct Lock{key:Vec<u8>,strings:Way,streams:Way,rights:Rights,/// Opened with the password of the owner.
    owner:bool,meta:bool}
fn hard(pass:&[u8],salt:&[u8],own:&[u8])->Vec<u8>{let mut k=hash(256,&[pass,salt,own].concat());let mut i=0;loop{let one=[pass,&k,own].concat();let many=one.repeat(64);let iv:[u8;16]=k[16..32].try_into().unwrap();let e=lock::aes(&k[..16],Some(&iv),&many,true).unwrap_or_default();let m=e[..16].iter().map(|b|*b as u32).sum::<u32>()%3;k=hash([256,384,512][m as usize],&e);i+=1;if i>=64&&*e.last().unwrap_or(&0) as usize<=i-32{break;}}k.truncate(32);k}
impl Lock{
    fn open(d:&Dict,id:&[u8],pass:&str)->Result<Self,Fail>{
        if d.get("Filter").as_name()!=Some("Standard"){return Err(Fail::Bad("This PDF is protected by another program or a certificate and cannot be opened here.".into()));}
        let (v,r)=(d.get("V").int().unwrap_or(0),d.get("R").int().unwrap_or(2));let n=if v==1{5}else{(d.get("Length").int().unwrap_or(40)/8).clamp(5,16) as usize};let n=if v==4{16}else{n};let (o,u)=(d.get("O").as_str().unwrap_or(&[]),d.get("U").as_str().unwrap_or(&[]));let bits=d.get("P").int().unwrap_or(-1) as i32;let meta=d.get("EncryptMetadata")!=&Obj::Bool(false);
        let way=|k:&str|if v<4{Way::Rc4}else{match d.get(k).as_name(){None|Some("Identity")=>Way::Plain,Some(f)=>match d.get("CF").at(f).at("CFM").as_name(){Some("AESV2")=>Way::Aes,Some("AESV3")=>Way::Aes256,Some("V2")=>Way::Rc4,_=>Way::Plain}}};let some=|b:i32|bits&1<<(b-1)!=0;let rights=Rights{print:some(3),change:some(4),copy:some(5),notes:some(6)||some(4),fill:some(9)||some(6)||some(4)};
        let make=|key:Vec<u8>,owner:bool|Self{key,strings:way("StrF"),streams:way("StmF"),rights:if owner{ALL}else{rights},owner,meta};
        if v>=5{let p=pass.as_bytes();let p=&p[..p.len().min(127)];if o.len()<48||u.len()<48{return Err(Fail::Bad("The protection of this PDF is damaged.".into()));}let h=|salt:&[u8],own:&[u8]|if r>=6{hard(p,salt,own)}else{hash(256,&[p,salt,own].concat())};let zero=[0u8;16];let get=|k:&[u8],e:&str|lock::aes(k,Some(&zero),d.get(e).as_str().and_then(|e|e.get(..32)).unwrap_or(&[0;32]),false).unwrap_or_default();
            if h(&o[32..40],&u[..48])==o[..32]{return Ok(make(get(&h(&o[40..48],&u[..48]),"OE"),true));}if h(&u[32..40],&[])==u[..32]{return Ok(make(get(&h(&u[40..48],&[]),"UE"),false));}return Err(Fail::Password);}
        let latin:Vec<u8>=pass.chars().map(|c|if (c as u32)<256{c as u8}else{b'?'}).collect();let pad=|p:&[u8]|{let mut v=p[..p.len().min(32)].to_vec();v.extend(&PAD[..32-v.len()]);v};
        let key=|p:&[u8]|{let mut b=pad(p);b.extend(o.get(..32).unwrap_or(o));b.extend((bits as u32).to_le_bytes());b.extend(id);if r>=4&&!meta{b.extend([0xff;4]);}let mut k=hash(5,&b);if r>=3{for _ in 0..50{k=hash(5,&k[..n]);}}k.truncate(n);k};
        let fits=|k:&[u8]|if r==2{lock::rc4(k,&PAD)==u}else{let mut b=PAD.to_vec();b.extend(id);let mut h=hash(5,&b);for i in 0..20u8{let k:Vec<u8>=k.iter().map(|c|c^i).collect();h=lock::rc4(&k,&h);}u.get(..16)==Some(&h[..])};
        let mut h=hash(5,&pad(&latin));if r>=3{for _ in 0..50{h=hash(5,&h[..n]);}}h.truncate(n);let mut user=o.get(..32).unwrap_or(o).to_vec();if r==2{user=lock::rc4(&h,&user);}else{for i in (0..20u8).rev(){let k:Vec<u8>=h.iter().map(|c|c^i).collect();user=lock::rc4(&k,&user);}}
        let k=key(&user);if fits(&k){return Ok(make(k,true));}let k=key(&latin);if fits(&k){return Ok(make(k,false));}Err(Fail::Password)
    }
    /// A new protection with AES and 256 bits. An empty first password lets everybody open the file.
    fn new(open:&str,own:&str,r:Rights)->(Self,Obj){let mut rnd=[0u8;80];let _=getrandom::fill(&mut rnd);let key=rnd[..32].to_vec();let own=if own.is_empty(){open}else{own};let cut=|p:&str|p.as_bytes()[..p.len().min(127)].to_vec();let (p,q)=(cut(open),cut(own));let zero=[0u8;16];
        let mut u=hard(&p,&rnd[32..40],&[]);u.extend(&rnd[32..48]);let ue=lock::aes(&hard(&p,&rnd[40..48],&[]),Some(&zero),&key,true).unwrap_or_default();let mut o=hard(&q,&rnd[48..56],&u);o.extend(&rnd[48..64]);let oe=lock::aes(&hard(&q,&rnd[56..64],&u),Some(&zero),&key,true).unwrap_or_default();
        let mut bits:i32=!0b11;for (b,on) in [(3,r.print),(12,r.print),(4,r.change),(11,r.change),(5,r.copy),(6,r.notes),(9,r.fill)]{if !on{bits&=!(1<<(b-1));}}let mut perm=(bits as u32).to_le_bytes().to_vec();perm.extend([0xff;4]);perm.extend(b"Tadb");perm.extend(&rnd[64..68]);let perms=lock::aes(&key,None,&perm,true).unwrap_or_default();
        let cf=Obj::dict(vec![("StdCF",Obj::dict(vec![("CFM",Obj::name("AESV3")),("AuthEvent",Obj::name("DocOpen")),("Length",Obj::Int(32))]))]);let d=Obj::dict(vec![("Filter",Obj::name("Standard")),("V",Obj::Int(5)),("R",Obj::Int(6)),("Length",Obj::Int(256)),("CF",cf),("StmF",Obj::name("StdCF")),("StrF",Obj::name("StdCF")),("O",Obj::str(&o)),("U",Obj::str(&u)),("OE",Obj::str(&oe)),("UE",Obj::str(&ue)),("Perms",Obj::str(&perms)),("P",Obj::Int(bits as i64))]);
        (Self{key,strings:Way::Aes256,streams:Way::Aes256,rights:ALL,owner:true,meta:true},d)}
    fn own(&self,w:Way,n:u32,g:u16)->Vec<u8>{if w==Way::Aes256{return self.key.clone();}let mut b=self.key.clone();b.extend(&n.to_le_bytes()[..3]);b.extend(g.to_le_bytes());if w==Way::Aes{b.extend(b"sAlT");}let mut k=hash(5,&b);k.truncate((self.key.len()+5).min(16));k}
    fn off(&self,w:Way,n:u32,g:u16,b:&[u8])->Vec<u8>{match w{Way::Plain=>b.to_vec(),Way::Rc4=>lock::rc4(&self.own(w,n,g),b),_=>{if b.len()<32||b.len()%16!=0&&b.len()<48{return vec![];}let iv:[u8;16]=b[..16].try_into().unwrap();let end=16+(b.len()-16)/16*16;let mut v=lock::aes(&self.own(w,n,g),Some(&iv),&b[16..end],false).unwrap_or_default();let p=*v.last().unwrap_or(&0) as usize;if (1..=16).contains(&p)&&p<=v.len(){v.truncate(v.len()-p);}v}}}
    fn on(&self,w:Way,n:u32,g:u16,b:&[u8])->Vec<u8>{match w{Way::Plain=>b.to_vec(),Way::Rc4=>lock::rc4(&self.own(w,n,g),b),_=>{let mut iv=[0u8;16];let _=getrandom::fill(&mut iv);let p=16-b.len()%16;let mut v=b.to_vec();v.extend(std::iter::repeat_n(p as u8,p));let mut o=iv.to_vec();o.extend(lock::aes(&self.own(w,n,g),Some(&iv),&v,true).unwrap_or_default());o}}}
}
fn each_string(o:&Obj,f:&dyn Fn(&[u8])->Vec<u8>)->Obj{match o{Obj::Str(s)=>Obj::Str(f(s).into()),Obj::Array(v)=>Obj::list(v.iter().map(|x|each_string(x,f)).collect()),Obj::Dict(d)=>Obj::Dict(Arc::new(Dict(d.0.iter().map(|(k,v)|(k.clone(),each_string(v,f))).collect()))),Obj::Stream(s)=>Obj::Stream(Arc::new(Stream{dict:Dict(s.dict.0.iter().map(|(k,v)|(k.clone(),each_string(v,f))).collect()),data:s.data.clone()})),o=>o.clone()}}

// ---- the file
#[derive(Clone,Debug,PartialEq)]pub enum Fail{Password,Bad(String)}
#[derive(Default)]struct Step{label:String,old:Vec<(u32,Option<Obj>)>,trailer:Dict,pages:Vec<u32>,seen:Vec<u32>}
pub struct Doc{objects:BTreeMap<u32,Obj>,gens:HashMap<u32,u16>,pub trailer:Dict,source:Arc<Vec<u8>>,/// Whether the file has its list of objects in a stream, where the last one is, and whether it had to be repaired.
    streamed:bool,start:usize,pub repaired:bool,lock:Option<Lock>,/// Protection for the next time it is saved.
    pub protect:Option<Option<(String,String,Rights)>>,pub pages:Vec<u32>,marks:HashMap<u32,u64>,tick:u64,undo:Vec<Step>,redo:Vec<Step>,open:Option<Step>,changed:BTreeSet<u32>,/// Nothing of the old file may be left when it is saved.
    pub rewrite:bool}
#[derive(Clone,Copy,Debug)]enum Spot{At(usize,u16),In(u32,u32)}
impl Doc{
    pub fn blank(w:f64,h:f64)->Self{let mut d=Self{objects:BTreeMap::new(),gens:HashMap::new(),trailer:Dict::default(),source:Arc::new(vec![]),streamed:true,start:0,repaired:false,lock:None,protect:None,pages:vec![3],marks:HashMap::new(),tick:1,undo:vec![],redo:vec![],open:None,changed:BTreeSet::new(),rewrite:false};d.objects.insert(1,Obj::dict(vec![("Type",Obj::name("Catalog")),("Pages",Obj::Ref(2))]));d.objects.insert(2,Obj::dict(vec![("Type",Obj::name("Pages")),("Kids",Obj::list(vec![Obj::Ref(3)])),("Count",Obj::Int(1))]));d.objects.insert(3,Obj::dict(vec![("Type",Obj::name("Page")),("Parent",Obj::Ref(2)),("MediaBox",Obj::reals(&[0.0,0.0,w,h])),("Resources",Obj::dict(vec![]))]));d.trailer.set("Root",Obj::Ref(1));d}
    pub fn read(bytes:Vec<u8>,pass:&str)->Result<Self,Fail>{
        let b=Arc::new(bytes);let head=find(&b[..b.len().min(2048)],b"%PDF-",0);if head.is_none()&&rfind(&b[b.len().saturating_sub(2048)..],b"%%EOF").is_none(){return Err(Fail::Bad("This is not a PDF file.".into()));}
        let mut d=Self::blank(595.0,842.0);d.objects.clear();d.trailer=Dict::default();d.source=b.clone();match d.load(head.unwrap_or(0),pass){Ok(())=>{},Err(Fail::Password)=>return Err(Fail::Password),Err(Fail::Bad(e))=>{if e.contains("protected"){return Err(Fail::Bad(e));}d.repair(pass)?;}}
        if d.pages.is_empty(){d.repair(pass)?;}if d.pages.is_empty(){return Err(Fail::Bad("This PDF has no pages that can be read.".into()));}Ok(d)
    }
    fn load(&mut self,base:usize,pass:&str)->Result<(),Fail>{
        let b=self.source.clone();let tail=b.len().saturating_sub(4096);let s=rfind(&b[tail..],b"startxref").map(|i|i+tail).ok_or_else(||bad(line!()))?;let mut l=Lexer::new(&b,s+9);let mut next=Some(l.whole().ok_or_else(||bad(line!()))? as usize);self.start=next.unwrap();
        let mut spots:HashMap<u32,Spot>=HashMap::new();let mut gone:BTreeSet<u32>=BTreeSet::new();let mut seen=BTreeSet::new();let mut first=true;let mut more:Vec<usize>=vec![];
        while let Some(at)=next.take().or_else(||more.pop()){if !seen.insert(at){continue;}let mut l=Lexer::new(&b,at);l.skip();if !l.is(b"xref")&&base>0{l.i=at+base;l.skip();}
            let t=if l.is(b"xref"){l.i+=4;loop{l.skip();if l.is(b"trailer"){l.i+=7;break;}let (a,n)=(l.whole().ok_or_else(||bad(line!()))? as u32,l.whole().ok_or_else(||bad(line!()))? as u32);if n>20_000_000{return Err(bad(line!()));}for i in 0..n{let off=l.whole().ok_or_else(||bad(line!()))? as usize;let g=l.whole().ok_or_else(||bad(line!()))? as u16;l.skip();let k=*l.b.get(l.i).ok_or_else(||bad(line!()))?;l.i+=1;let id=a+i;if k==b'n'{if off>0&&!gone.contains(&id){spots.entry(id).or_insert(Spot::At(off+if b.get(off..).is_some_and(|t|starts(t,id)){0}else{base},g));}}else if k==b'f'{if !spots.contains_key(&id){gone.insert(id);}}else{return Err(bad(line!()));}}}
                let Some(Token::Value(t))=l.next(true,0) else{return Err(bad(line!()))};if let Some(x)=t.at("XRefStm").int(){more.push(x as usize);}t}
            else{let (_,o,_)=object(&b,l.i,&|_|None).ok_or_else(||bad(line!()))?;let Obj::Stream(s)=&o else{return Err(bad(line!()))};if first{self.streamed=true;}let v=self.unpack(s);let w:Vec<usize>=s.dict.get("W").array().iter().map(|x|x.int().unwrap_or(0).clamp(0,8) as usize).collect();if w.len()<3{return Err(bad(line!()));}let size=s.dict.get("Size").int().unwrap_or(0);let index:Vec<i64>=match s.dict.get("Index"){Obj::Array(v)=>v.iter().filter_map(|x|x.int()).collect(),_=>vec![0,size]};let line=w[0]+w[1]+w[2];if line==0{return Err(bad(line!()));}let mut rows=v.chunks_exact(line);
                for p in index.chunks_exact(2){for i in 0..p[1]{let Some(r)=rows.next() else{break};let get=|a:usize,n:usize|r[a..a+n].iter().fold(0u64,|v,c|v<<8|*c as u64);let k=if w[0]==0{1}else{get(0,w[0])};let (x,y)=(get(w[0],w[1]),get(w[0]+w[1],w[2]));let id=(p[0]+i) as u32;match k{1=>{if !gone.contains(&id){spots.entry(id).or_insert(Spot::At(x as usize+if base>0&&!b.get(x as usize..).is_some_and(|t|starts(t,id)){base}else{0},y as u16));}}2=>{if !gone.contains(&id){spots.entry(id).or_insert(Spot::In(x as u32,y as u32));}}_=>{if !spots.contains_key(&id){gone.insert(id);}}}}}o};
            if first{if !matches!(t,Obj::Stream(_)){self.streamed=false;}}first=false;let e=t.entries().unwrap().clone();for (k,v) in e.0{if self.trailer.get(&k).is_null(){if !matches!(&*k,"Length"|"Filter"|"DecodeParms"|"W"|"Index"|"Type"|"Prev"|"XRefStm"){self.trailer.set(&k,v);}}}
            if next.is_none(){next=t.at("Prev").int().filter(|p|*p>0).map(|p|p as usize);}}
        // Objects at their places.
        let length=|n:u32|{if let Some(Spot::At(o,_))=spots.get(&n){object(&b,*o,&|_|None).and_then(|o|o.1.int())}else{None}};let mut packs:BTreeMap<u32,Vec<(u32,u32)>>=BTreeMap::new();
        for (id,s) in &spots{match s{Spot::At(o,_)=>{match object(&b,*o,&length){Some((n,v,g)) if n==*id=>{if g>0{self.gens.insert(n,g);}self.objects.insert(n,v);}_=>{if !b.get(*o..).is_some_and(|t|t.is_empty()){return Err(bad(line!()));}}}}Spot::In(p,i)=>packs.entry(*p).or_default().push((*i,*id))}}
        self.unlock(pass)?;for (p,l) in packs{let Some(all)=self.objects.get(&p).cloned() else{return Err(bad(line!()))};let all=self.packed(&all);for (_,id) in l{if let Some(v)=all.iter().rev().find(|o|o.0==id){self.objects.insert(id,v.1.clone());}}}
        self.finish();if self.pages.is_empty(){return Err(bad(line!()));}Ok(())
    }
    fn finish(&mut self){self.objects.retain(|_,o|!matches!(o.at("Type").as_name(),Some("ObjStm"|"XRef")));self.pages=self.find_pages();}
    /// Everything that looks like an object, when the list of objects is wrong.
    fn repair(&mut self,pass:&str)->Result<(),Fail>{
        self.objects.clear();self.gens.clear();self.trailer=Dict::default();self.lock=None;self.repaired=true;let b=self.source.clone();let mut i=0;let mut spots:BTreeMap<u32,usize>=BTreeMap::new();let mut order=vec![];
        while let Some(p)=find(&b,b"obj",i){i=p+3;if p>=3&&&b[p-3..p]==b"end"{continue;}let back=|mut e:usize,f:fn(u8)->bool|{while e>0&&f(b[e-1]){e-=1;}e};let g1=back(p,blank);let g0=back(g1,|c|c.is_ascii_digit());let n1=back(g0,blank);let n0=back(n1,|c|c.is_ascii_digit());if g0==g1||n0==n1||n1==g0{continue;}if let Some(n)=std::str::from_utf8(&b[n0..n1]).ok().and_then(|t|t.parse::<u32>().ok()){spots.insert(n,n0);order.push(n0);}}
        let length=|n:u32|spots.get(&n).and_then(|o|object(&b,*o,&|_|None)).and_then(|o|o.1.int());for (n,o) in &spots{if let Some((_,v,g))=object(&b,*o,&length){if g>0{self.gens.insert(*n,g);}self.objects.insert(*n,v);}}
        let mut i=0;while let Some(p)=find(&b,b"trailer",i){i=p+7;if let Some(Token::Value(t))=Lexer::new(&b,i).next(true,0)&&let Some(d)=t.entries(){for (k,v) in &d.0{if matches!(&**k,"Root"|"Info"|"Encrypt"|"ID"){self.trailer.set(k,v.clone());}}}}
        let heads:Vec<Obj>=self.objects.values().filter(|o|o.at("Type").as_name()==Some("XRef")).cloned().collect();for t in heads{for (k,v) in &t.entries().unwrap().0{if matches!(&**k,"Root"|"Info"|"Encrypt"|"ID"){self.trailer.set(k,v.clone());}}}
        self.unlock(pass)?;let packs:Vec<Obj>=self.objects.values().filter(|o|o.at("Type").as_name()==Some("ObjStm")).cloned().collect();for p in packs{for (n,v) in self.packed(&p){self.objects.entry(n).or_insert(v);}}
        if self.get(self.trailer.get("Root")).at("Pages").is_null(){let n=self.objects.iter().rev().find(|o|o.1.at("Type").as_name()==Some("Catalog")).map(|o|*o.0);if let Some(n)=n{self.trailer.set("Root",Obj::Ref(n));}}
        self.finish();if self.pages.is_empty(){let l:Vec<u32>=self.objects.iter().filter(|o|o.1.at("Type").as_name()==Some("Page")).map(|o|*o.0).collect();if !l.is_empty(){let top=self.fresh();let root=match self.trailer.get("Root"){Obj::Ref(n)=>*n,_=>top+1};let mut c=self.object(root).entries().cloned().unwrap_or_default();c.set("Type",Obj::name("Catalog"));c.set("Pages",Obj::Ref(top));self.objects.insert(top,Obj::Null);self.objects.insert(root,Obj::Dict(Arc::new(c)));self.trailer.set("Root",Obj::Ref(root));self.pages=l;self.tree();self.changed.clear();}}Ok(())
    }
    fn unlock(&mut self,pass:&str)->Result<(),Fail>{
        let own=self.trailer.get("Encrypt").as_ref();let e=self.get(self.trailer.get("Encrypt"));let Some(d)=e.entries() else{return Ok(())};let id=self.get(self.trailer.get("ID")).array().first().and_then(|o|o.as_str()).unwrap_or(&[]).to_vec();let l=Lock::open(d,&id,pass)?;
        for (n,o) in self.objects.iter_mut(){if Some(*n)==own||o.at("Type").as_name()==Some("XRef"){continue;}let g=self.gens.get(n).copied().unwrap_or(0);if l.strings!=Way::Plain{let v=each_string(o,&|s|l.off(l.strings,*n,g,s));*o=if let (false,Obj::Dict(d))=(o.at("ByteRange").is_null(),&v){let mut d=(**d).clone();d.set("Contents",o.at("Contents").clone());Obj::Dict(Arc::new(d))}else{v};}if let Obj::Stream(s)=o{let crypt=s.dict.get("Filter").as_name()==Some("Crypt")||s.dict.get("Filter").array().first().and_then(|f|f.as_name())==Some("Crypt");if l.streams==Way::Plain||crypt||!l.meta&&s.dict.get("Type").as_name()==Some("Metadata"){continue;}*o=Obj::Stream(Arc::new(Stream{dict:s.dict.clone(),data:Data::new(l.off(l.streams,*n,g,s.data.bytes()))}));}}
        self.lock=Some(l);Ok(())
    }
    fn packed(&self,o:&Obj)->Vec<(u32,Obj)>{let Obj::Stream(s)=o else{return vec![]};let v=self.unpack(s);let (n,first)=(self.get(s.dict.get("N")).int().unwrap_or(0).max(0) as usize,self.get(s.dict.get("First")).int().unwrap_or(0).max(0) as usize);let mut l=Lexer::new(&v,0);let mut at=vec![];for _ in 0..n{let (Some(a),Some(b))=(l.whole(),l.whole()) else{break};at.push((a as u32,b as usize));}at.into_iter().filter_map(|(id,o)|if let Some(Token::Value(x))=Lexer::new(&v,first+o).next(true,0){Some((id,x))}else{None}).collect()}
    pub fn rights(&self)->Rights{self.lock.as_ref().map_or(ALL,|l|l.rights)}
    pub fn is_locked(&self)->bool{match &self.protect{Some(p)=>p.is_some(),None=>self.lock.is_some()}}
    /// The password of the owner lifts the limits.
    pub fn owner(&mut self,pass:&str)->bool{let d=self.get(self.trailer.get("Encrypt"));let id=self.get(self.trailer.get("ID")).array().first().and_then(|o|o.as_str()).unwrap_or(&[]).to_vec();match d.entries().map(|d|Lock::open(d,&id,pass)){Some(Ok(l)) if l.owner=>{self.lock=Some(l);true},_=>false}}

    // Looking things up.
    pub fn object(&self,n:u32)->Obj{self.objects.get(&n).cloned().unwrap_or(Obj::Null)}
    pub fn get(&self,o:&Obj)->Obj{let mut o=o.clone();for _ in 0..30{match o{Obj::Ref(n)=>o=self.object(n),o=>return o}}Obj::Null}
    pub fn at(&self,o:&Obj,k:&str)->Obj{self.get(self.get(o).at(k))}
    /// An entry of a page, or of the group of pages it is in.
    pub fn page_entry(&self,page:u32,k:&str)->Obj{let mut o=self.object(page);for _ in 0..60{let v=self.get(o.at(k));if !v.is_null(){return v;}let p=o.at("Parent").clone();if p.is_null(){break;}o=self.get(&p);}Obj::Null}
    pub fn rect(&self,o:&Obj)->Option<[f64;4]>{let v:Vec<f64>=self.get(o).array().iter().filter_map(|x|self.get(x).num()).collect();(v.len()==4).then(||[v[0].min(v[2]),v[1].min(v[3]),v[0].max(v[2]),v[1].max(v[3])])}
    /// The visible part of a page and how far it is turned.
    pub fn frame(&self,page:u32)->([f64;4],i32){let m=self.rect(&self.page_entry(page,"MediaBox")).filter(|r|r[2]-r[0]>1.0&&r[3]-r[1]>1.0).unwrap_or([0.0,0.0,612.0,792.0]);let c=self.rect(&self.page_entry(page,"CropBox")).map(|c|[c[0].max(m[0]),c[1].max(m[1]),c[2].min(m[2]),c[3].min(m[3])]).filter(|r|r[2]-r[0]>1.0&&r[3]-r[1]>1.0).unwrap_or(m);(c,(self.page_entry(page,"Rotate").int().unwrap_or(0) as i32).rem_euclid(360)/90*90)}
    fn find_pages(&self)->Vec<u32>{let mut o=vec![];let mut seen=BTreeSet::new();let root=self.get(self.trailer.get("Root"));fn go(d:&Doc,r:&Obj,o:&mut Vec<u32>,seen:&mut BTreeSet<u32>,deep:usize){let Some(n)=r.as_ref() else{return};if deep>200||!seen.insert(n){return;}let p=d.object(n);let kids=d.get(p.at("Kids"));if p.entries().is_none(){return;}if matches!(kids,Obj::Array(_))&&p.at("Type").as_name()!=Some("Page"){for k in kids.array(){go(d,k,o,seen,deep+1);}}else{o.push(n);}}go(self,root.at("Pages"),&mut o,&mut seen,0);o}
    /// What a stream holds. Pictures stay in their own format.
    pub fn unpack(&self,s:&Stream)->Vec<u8>{self.unpack_to(s).0}
    /// The rest says which filter could not be taken off.
    pub fn unpack_to(&self,s:&Stream)->(Vec<u8>,Option<String>){let mut v=s.data.bytes().to_vec();let f=self.get(if s.dict.get("Filter").is_null(){s.dict.get("F")}else{s.dict.get("Filter")});let p=self.get(if s.dict.get("DecodeParms").is_null(){s.dict.get("DP")}else{s.dict.get("DecodeParms")});let (f,p):(Vec<Obj>,Vec<Obj>)=match f{Obj::Array(a)=>(a.iter().map(|x|self.get(x)).collect(),p.array().iter().map(|x|self.get(x)).collect()),Obj::Null=>return (v,None),x=>(vec![x],vec![match &p{Obj::Array(a)=>a.first().map_or(Obj::Null,|x|self.get(x)),p=>p.clone()}])};
        for (i,n) in f.iter().enumerate(){let none=Obj::Null;let q=p.get(i).unwrap_or(&none);v=match n.as_name().unwrap_or(""){"FlateDecode"|"Fl"=>unpredict(inflate(&v).unwrap_or_default(),q),"LZWDecode"|"LZW"=>unpredict(lzw(&v,q.at("EarlyChange").int()!=Some(0)),q),"ASCII85Decode"|"A85"=>ascii85(v.strip_prefix(b"<~").unwrap_or(&v)),"ASCIIHexDecode"|"AHx"=>{let mut l=Lexer::new(&v,0);l.i=0;let mut t=vec![b'<'];t.extend(&v);t.push(b'>');if let Obj::Str(s)=Lexer::new(&t,0).hex(){s.to_vec()}else{vec![]}},"RunLengthDecode"|"RL"=>runs(&v),"Crypt"=>v,n=>return (v,Some(n.to_owned()))};}(v,None)}
    /// The drawing instructions of a page in one piece.
    pub fn content(&self,page:u32)->Vec<u8>{match self.get(self.object(page).at("Contents")){Obj::Stream(s)=>self.unpack(&s),Obj::Array(v)=>{let mut o=vec![];for x in v.iter(){if let Obj::Stream(s)=self.get(x){o.extend(self.unpack(&s));o.push(b'\n');}}o}_=>vec![]}}

    // Changing.
    pub fn step(&mut self,label:&str){self.done();self.redo.clear();self.open=Some(Step{label:label.into(),old:vec![],trailer:self.trailer.clone(),pages:self.pages.clone(),seen:vec![]});}
    pub fn done(&mut self){if let Some(s)=self.open.take()&&(!s.old.is_empty()||s.trailer!=self.trailer||s.pages!=self.pages){self.undo.push(s);if self.undo.len()>200{self.undo.remove(0);}}}
    /// Run a change as one step; nothing is left of it when it fails.
    pub fn act<T>(&mut self,label:&str,f:impl FnOnce(&mut Self)->Out<T>)->Out<T>{self.step(label);match f(self){Ok(v)=>{self.done();Ok(v)}Err(e)=>{self.done();if self.undo.last().is_some_and(|s|s.label==label){self.back(false);self.redo.pop();}Err(e)}}}
    /// Take back what the open step did so far, to do it again in another way.
    pub fn again(&mut self){if let Some(mut s)=self.open.take(){for (n,o) in s.old.drain(..).rev(){match o{Some(v)=>{self.objects.insert(n,v);}None=>{self.objects.remove(&n);self.changed.remove(&n);}}}self.trailer=s.trailer.clone();self.pages=s.pages.clone();for p in &s.seen{self.tick+=1;self.marks.insert(*p,self.tick);}self.open=Some(s);}}
    pub fn is_open(&self)->bool{self.open.is_some()}
    pub fn can(&self,forward:bool)->Option<&str>{if forward{&self.redo}else{&self.undo}.last().map(|s|s.label.as_str())}
    pub fn back(&mut self,forward:bool)->Option<String>{self.done();let mut s=if forward{self.redo.pop()?}else{self.undo.pop()?};for (n,o) in &mut s.old{let now=match o.take(){Some(v)=>self.objects.insert(*n,v),None=>self.objects.remove(n)};*o=now;self.changed.insert(*n);}std::mem::swap(&mut s.trailer,&mut self.trailer);std::mem::swap(&mut s.pages,&mut self.pages);for p in &s.seen{self.tick+=1;self.marks.insert(*p,self.tick);}let l=s.label.clone();if forward{self.undo.push(s);}else{self.redo.push(s);}Some(l)}
    pub fn put(&mut self,n:u32,o:Obj){let was=if o.is_null(){self.objects.remove(&n)}else{self.objects.insert(n,o)};self.changed.insert(n);if let Some(s)=&mut self.open&&!s.old.iter().any(|x|x.0==n){s.old.push((n,was));}}
    pub fn fresh(&self)->u32{self.objects.keys().next_back().copied().unwrap_or(0).max(self.trailer.get("Size").int().unwrap_or(1) as u32-1).max(self.changed.last().copied().unwrap_or(0))+1}
    pub fn add(&mut self,o:Obj)->u32{let n=self.fresh();self.put(n,o);n}
    pub fn stream(&mut self,v:Vec<(&str,Obj)>,b:&[u8])->u32{let mut d=Dict(v.into_iter().map(|(k,v)|(k.into(),v)).collect());d.set("Filter",Obj::name("FlateDecode"));self.add(Obj::Stream(Arc::new(Stream{dict:d,data:Data::new(deflate(b))})))}
    /// Change entries of an object. None takes one out.
    pub fn edit(&mut self,n:u32,f:impl FnOnce(&mut Dict)){let o=self.object(n);let new=match &o{Obj::Stream(s)=>{let mut s=(**s).clone();f(&mut s.dict);Obj::Stream(Arc::new(s))}o=>{let mut d=o.entries().cloned().unwrap_or_default();f(&mut d);Obj::Dict(Arc::new(d))}};if new!=o{self.put(n,new);}}
    /// The page looks different now.
    pub fn touch(&mut self,page:u32){self.tick+=1;self.marks.insert(page,self.tick);if let Some(s)=&mut self.open&&!s.seen.contains(&page){s.seen.push(page);}}
    pub fn version(&self,page:u32)->u64{self.marks.get(&page).copied().unwrap_or(0)}
    pub fn is_changed(&self)->bool{!self.changed.is_empty()||self.protect.is_some()}
    /// New drawing instructions for a page.
    pub fn set_content(&mut self,page:u32,b:&[u8]){let n=self.stream(vec![],b);self.edit(page,|d|d.set("Contents",Obj::Ref(n)));self.touch(page);}
    /// Resources that belong to this page alone, so that adding to them changes no other page.
    pub fn resources(&mut self,page:u32)->Dict{let own=self.page_entry(page,"Resources");own.entries().cloned().unwrap_or_default()}
    /// Give a resource a name on a page: `kind` is Font, XObject, ExtGState …
    pub fn resource(&mut self,page:u32,kind:&str,base:&str,o:Obj)->String{let mut r=self.resources(page);let mut k=self.get(r.get(kind)).entries().cloned().unwrap_or_default();if let Some(e)=k.0.iter().find(|e|e.1==o){return e.0.to_string();}let n=(1..).map(|i|format!("{base}{i}")).find(|n|k.get(n).is_null()).unwrap();k.set(&n,o);r.set(kind,Obj::Dict(Arc::new(k)));self.edit(page,|d|d.set("Resources",Obj::Dict(Arc::new(r))));n}
    /// Bring the tree of pages in line with the list. Pages keep what they got from their groups.
    fn tree(&mut self){let root=self.trailer.get("Root").as_ref().unwrap_or(1);let old=self.object(root).at("Pages").as_ref();let top=self.object(root).at("Pages").as_ref().unwrap_or_else(||self.fresh());let pages=self.pages.clone();
        for p in &pages{let mut add=vec![];for k in ["Resources","MediaBox","CropBox","Rotate"]{if self.object(*p).at(k).is_null(){let v=self.page_entry(*p,k);if !v.is_null(){add.push((k,v));}}}if !add.is_empty()||self.object(*p).at("Parent").as_ref()!=Some(top){self.edit(*p,|d|{for (k,v) in add{d.set(k,v);}d.set("Parent",Obj::Ref(top));d.set("Type",Obj::name("Page"));});}}
        self.put(top,Obj::dict(vec![("Type",Obj::name("Pages")),("Count",Obj::Int(pages.len() as i64)),("Kids",Obj::list(pages.iter().map(|p|Obj::Ref(*p)).collect()))]));if old!=Some(top){self.edit(root,|d|d.set("Pages",Obj::Ref(top)));}}
    /// A new order, with pages left out or added.
    pub fn arrange(&mut self,l:Vec<u32>)->Out{if l.is_empty(){return Err("A PDF needs at least one page.".into());}let gone:Vec<u32>=self.pages.iter().filter(|p|!l.contains(p)).copied().collect();
        // Everything is taken over from the groups before the tree changes.
        let all=self.pages.clone();for p in &all{let mut add=vec![];for k in ["Resources","MediaBox","CropBox","Rotate"]{if self.object(*p).at(k).is_null(){let v=self.page_entry(*p,k);if !v.is_null(){add.push((k,v));}}}if !add.is_empty(){self.edit(*p,|d|for (k,v) in add{d.set(k,v);});}}
        self.pages=l;self.tree();if !gone.is_empty(){self.forget(&gone);}Ok(())}
    /// Bookmarks and form fields on pages that are gone lead nowhere.
    fn forget(&mut self,gone:&[u32]){let root=self.get(self.trailer.get("Root"));let form=self.get(root.at("AcroForm"));if form.entries().is_some(){let dead:BTreeSet<u32>=gone.iter().flat_map(|p|self.at(&Obj::Ref(*p),"Annots").array().iter().filter_map(|a|a.as_ref()).collect::<Vec<_>>()).collect();if !dead.is_empty(){fn keep(d:&mut Doc,l:&[Obj],dead:&BTreeSet<u32>,deep:usize)->Vec<Obj>{l.iter().filter(|o|{let Some(n)=o.as_ref() else{return true};if dead.contains(&n){return false;}let kids=d.at(o,"Kids");if deep<20&&!kids.array().is_empty(){let k=keep(d,kids.array(),dead,deep+1);if k.is_empty(){return false;}if k.len()!=kids.array().len(){d.edit(n,|x|x.set("Kids",Obj::list(k)));}}true}).cloned().collect()}
        let l=self.get(form.at("Fields")).array().to_vec();let new=keep(self,&l,&dead,0);if new.len()!=l.len(){self.set_form("Fields",Obj::list(new));}}}}
    /// An entry of the catalogue.
    pub fn root(&self)->Obj{self.get(self.trailer.get("Root"))}
    pub fn set_root(&mut self,k:&str,v:Obj){if let Some(n)=self.trailer.get("Root").as_ref(){self.edit(n,|d|d.set(k,v));}}
    pub fn set_form(&mut self,k:&str,v:Obj){let r=self.root();match r.at("AcroForm"){Obj::Ref(n)=>{let n=*n;self.edit(n,|d|d.set(k,v));}o=>{let mut d=o.entries().cloned().unwrap_or_default();d.set(k,v);self.set_root("AcroForm",Obj::Dict(Arc::new(d)));}}}

    // Taking over pages.
    /// Copy an object of another file with everything it uses.
    pub fn import(&mut self,from:&Doc,o:&Obj,map:&mut HashMap<u32,u32>)->Obj{match o{Obj::Ref(n)=>{if let Some(m)=map.get(n){return Obj::Ref(*m);}let v=from.object(*n);if v.is_null(){return Obj::Null;}let m=self.add(Obj::Bool(false));map.insert(*n,m);let v=self.import(from,&v,map);self.put(m,v);Obj::Ref(m)}Obj::Array(v)=>Obj::list(v.iter().map(|x|self.import(from,x,map)).collect()),Obj::Dict(d)=>Obj::Dict(Arc::new(self.import_dict(from,d,map))),Obj::Stream(s)=>{let dict=self.import_dict(from,&s.dict,map);Obj::Stream(Arc::new(Stream{dict,data:s.data.clone()}))}o=>o.clone()}}
    fn import_dict(&mut self,from:&Doc,d:&Dict,map:&mut HashMap<u32,u32>)->Dict{let page=d.get("Type").as_name()==Some("Page");Dict(d.0.iter().filter(|(k,_)|!(page&&matches!(&**k,"Parent"|"B"|"StructParents"))&&&**k!="StructParent").map(|(k,v)|(k.clone(),self.import(from,v,map))).filter(|e|!e.1.is_null()).collect())}
    /// The same content without undo and protection, to take pages from.
    pub fn twin(&self)->Self{Self{objects:self.objects.clone(),gens:HashMap::new(),trailer:self.trailer.clone(),source:Arc::default(),streamed:true,start:0,repaired:false,lock:None,protect:None,pages:self.pages.clone(),marks:HashMap::new(),tick:0,undo:vec![],redo:vec![],open:None,changed:BTreeSet::new(),rewrite:false}}
    /// Copies of pages of another file. Links between them stay, links to pages left behind go.
    pub fn pages_from(&mut self,from:&Doc,l:&[u32])->Vec<u32>{let mut map:HashMap<u32,u32>=HashMap::new();for p in l{let n=self.add(Obj::Bool(false));map.insert(*p,n);}for p in &from.pages{if !l.contains(p){map.entry(*p).or_insert(0);}}let mut out=vec![];
        for p in l{let mut d=from.object(*p).entries().cloned().unwrap_or_default();for k in ["Resources","MediaBox","CropBox","Rotate"]{if d.get(k).is_null(){d.set(k,from.page_entry(*p,k));}}
            // Fields bring their names along, but not the other fields.
            let v=self.import_dict(from,&d,&mut map);let n=map[p];self.put(n,Obj::Dict(Arc::new(v)));out.push(n);}
        // Nothing may point at a page that was not taken along.
        let new:Vec<u32>=map.values().copied().filter(|n|*n>0).collect();fn clean(o:&Obj)->Obj{match o{Obj::Ref(0)=>Obj::Null,Obj::Array(v)=>Obj::list(v.iter().map(clean).collect()),Obj::Dict(d)=>Obj::Dict(Arc::new(Dict(d.0.iter().map(|(k,v)|(k.clone(),clean(v))).filter(|e|!e.1.is_null()).collect()))),o=>o.clone()}}for n in new{let o=self.object(n);let c=clean(&o);if c!=o{self.put(n,c);}}
        let fields:Vec<Obj>=out.iter().flat_map(|p|self.at(&Obj::Ref(*p),"Annots").array().to_vec()).filter(|a|self.at(a,"Subtype").as_name()==Some("Widget")).map(|mut a|{for _ in 0..20{let p=self.get(&a).at("Parent").clone();if p.as_ref().is_none(){break;}a=p;}a}).collect();if !fields.is_empty(){let form=self.get(self.root().at("AcroForm"));let mut l=self.get(form.at("Fields")).array().to_vec();for f in fields{if !l.contains(&f){l.push(f);}}self.set_form("Fields",Obj::list(l));for k in ["DR","DA"]{if form.at(k).is_null(){let v=from.get(from.get(from.root().at("AcroForm")).at(k));if !v.is_null(){let v=self.import(from,&v,&mut map);self.set_form(k,v);}}}}
        out}

    // Writing.
    fn reach(&self,from:&[&Obj],stop:&dyn Fn(&str,&Dict)->bool)->BTreeSet<u32>{let mut o=BTreeSet::new();let mut todo:Vec<Obj>=from.iter().map(|x|(*x).clone()).collect();while let Some(x)=todo.pop(){match &x{Obj::Ref(n)=>{if o.insert(*n)&&let Some(v)=self.objects.get(n){todo.push(v.clone());}}Obj::Array(v)=>todo.extend(v.iter().filter(|x|matches!(x,Obj::Ref(_)|Obj::Array(_)|Obj::Dict(_))).cloned()),x=>if let Some(d)=x.entries(){todo.extend(d.0.iter().filter(|e|!stop(&e.0,d)&&matches!(e.1,Obj::Ref(_)|Obj::Array(_)|Obj::Dict(_))).map(|e|e.1.clone()));}}}o.retain(|n|self.objects.contains_key(n));o}
    /// One page as a small file of its own, to be drawn. `without`: comments that are left out.
    pub fn single(&self,page:u32,without:&[u32])->Vec<u8>{
        let mut p=self.object(page).entries().cloned().unwrap_or_default();for k in ["Resources","MediaBox","CropBox","Rotate"]{if p.get(k).is_null(){p.set(k,self.page_entry(page,k));}}for k in ["B","AA","Metadata","PieceInfo","Thumb","StructParents"]{p.set(k,Obj::Null);}
        let notes:Vec<Obj>=self.get(p.get("Annots")).array().iter().filter(|a|!a.as_ref().is_some_and(|n|without.contains(&n))).filter(|a|{let t=self.at(a,"Subtype");t.as_name()!=Some("Popup")&&!self.at(a,"AP").is_null()}).cloned().collect();p.set("Annots",if notes.is_empty(){Obj::Null}else{Obj::list(notes)});p.set("Parent",Obj::Ref(u32::MAX));let p=Obj::Dict(Arc::new(p));
        let stop=|k:&str,_:&Dict|matches!(k,"Parent"|"P"|"Popup"|"A"|"AA"|"Dest"|"IRT"|"StructParent"|"Metadata"|"PieceInfo");let layers=self.root().at("OCProperties").clone();let ids=self.reach(&[&p,&layers],&stop);
        let cut=|o:&Obj|->Obj{match o.entries(){Some(d) if d.0.iter().any(|e|matches!(&*e.0,"Parent"|"P"|"Popup"|"A"|"AA"|"Dest"|"IRT"))&&!matches!(o,Obj::Stream(_))=>{let mut d=d.clone();d.0.retain(|e|!matches!(&*e.0,"Parent"|"P"|"Popup"|"A"|"AA"|"Dest"|"IRT"));Obj::Dict(Arc::new(d))}_=>o.clone()}};
        let top=self.fresh();let mut w=Writer::new("1.7",None);let page_=Obj::Dict(Arc::new({let mut d=p.entries().unwrap().clone();d.set("Parent",Obj::Ref(top));d}));for n in ids{w.object(n,0,&cut(&self.object(n)));}w.object(top,0,&Obj::dict(vec![("Type",Obj::name("Pages")),("Count",Obj::Int(1)),("Kids",Obj::list(vec![Obj::Ref(top+1)]))]));w.object(top+1,0,&page_);let mut c=vec![("Type",Obj::name("Catalog")),("Pages",Obj::Ref(top))];if !layers.is_null(){c.push(("OCProperties",layers));}w.object(top+2,0,&Obj::dict(c));w.table(&Dict(vec![("Root".into(),Obj::Ref(top+2))]),None)
    }
    /// Whether somebody signed this file, so that it may only be added to.
    pub fn signed(&self)->bool{!self.source.is_empty()&&self.objects.values().any(|o|!o.at("ByteRange").is_null()&&!o.at("Contents").is_null())}
    fn dated(&mut self){let info=self.trailer.get("Info").as_ref().filter(|n|self.object(*n).entries().is_some());let now=now();let n=info.unwrap_or_else(||{let n=self.fresh();self.trailer.set("Info",Obj::Ref(n));n});self.edit(n,|d|{d.set("ModDate",Obj::str(now.as_bytes()));if d.get("Producer").is_null(){d.set("Producer",Obj::text("Rust Office Suite"));}});}
    /// The file as it is now. `plain`: objects that have to stand open in the file.
    pub fn save(&mut self,plain:&[u32])->Vec<u8>{let open=self.open.take();self.dated();let v=if self.signed()&&!self.repaired&&!self.rewrite&&self.protect.is_none(){self.append(plain)}else{self.write(plain)};self.open=open;v}
    fn write(&self,plain:&[u32])->Vec<u8>{
        let mut t=Dict::default();for k in ["Root","Info"]{t.set(k,self.trailer.get(k).clone());}let mut id=self.get(self.trailer.get("ID")).array().first().cloned().filter(|i|i.as_str().is_some()).unwrap_or_else(||{let mut r=[0u8;16];let _=getrandom::fill(&mut r);Obj::str(&r)});let mut r=[0u8;16];let _=getrandom::fill(&mut r);let mut key=None;let mut lock_dict=None;
        match &self.protect{Some(Some((a,b,r)))=>{let (l,d)=Lock::new(a,b,*r);key=Some(l);lock_dict=Some(d);}Some(None)=>{}None=>{if let Some(l)=&self.lock{key=Some(l.clone());lock_dict=Some(self.get(self.trailer.get("Encrypt")));}}}if let Obj::Str(_)=&id{}else{id=Obj::str(&r);}t.set("ID",Obj::list(vec![id,Obj::str(&r)]));
        let ids=self.reach(&[t.get("Root"),t.get("Info")],&|_,_|false);let mut w=Writer::new("1.7",key);let mut top=self.fresh();let enc=lock_dict.map(|d|{let n=top;top+=1;(n,d)});
        let mut small=vec![];for n in &ids{let o=&self.objects[n];if matches!(o,Obj::Stream(_))||plain.contains(n){w.object(*n,0,o);}else{small.push((*n,o));}}
        for part in small.chunks(150){let (mut head,mut body)=(String::new(),vec![]);for (n,o) in part{head+=&format!("{n} {} ",body.len());print(o,&mut body,&|_|0);body.push(b'\n');}let first=head.len();let mut all=head.into_bytes();all.extend(body);let s=Obj::Stream(Arc::new(Stream{dict:Dict(vec![("Type".into(),Obj::name("ObjStm")),("N".into(),Obj::Int(part.len() as i64)),("First".into(),Obj::Int(first as i64)),("Filter".into(),Obj::name("FlateDecode"))]),data:Data::new(deflate(&all))}));w.object(top,0,&s);for (i,(n,_)) in part.iter().enumerate(){w.at.insert(*n,(2,top as u64,i as u64));}top+=1;}
        if let Some((n,d))=enc{let k=w.lock.take();w.object(n,0,&d);w.lock=k;t.set("Encrypt",Obj::Ref(n));}w.list(&t,top,None)
    }
    /// The old file with the changes behind it, so that signatures stay valid.
    fn append(&self,plain:&[u32])->Vec<u8>{let _=plain;let mut w=Writer::new("",self.lock.clone());w.out=self.source.to_vec();if w.out.last()!=Some(&b'\n'){w.out.push(b'\n');}for n in &self.changed{if let Some(o)=self.objects.get(n){w.object(*n,self.gens.get(n).copied().unwrap_or(0),o);}}let g=self.gens.clone();w.gens=g;let mut t=Dict::default();for k in ["Root","Info","ID","Encrypt"]{t.set(k,self.trailer.get(k).clone());}if self.streamed{w.list(&t,self.fresh(),Some(self.start))}else{w.table(&t,Some((self.start,self.fresh())))}}
    /// Written as it will be, then read again: the state after saving.
    pub fn saved(&mut self,bytes:Vec<u8>){let start=rfind(&bytes[bytes.len().saturating_sub(4096)..],b"startxref").map(|i|i+bytes.len().saturating_sub(4096)).and_then(|i|Lexer::new(&bytes,i+9).whole()).unwrap_or(0);let whole=!(self.signed()&&!self.repaired&&!self.rewrite&&self.protect.is_none());self.start=start as usize;self.source=Arc::new(bytes);self.changed.clear();if whole{self.rewrite=false;self.streamed=true;self.gens.clear();self.repaired=false;}if let Some(p)=self.protect.take(){match p{None=>{self.lock=None;self.trailer.set("Encrypt",Obj::Null);}Some(_)=>{}}}}
}
/// Why a file could not be read the short way; it is repaired then.
fn bad(line:u32)->Fail{if cfg!(test)&&std::env::var("OFFICE_WHY").is_ok(){println!("why {line}");}Fail::Bad("damaged".into())}
/// "12 0 obj" stands here.
fn starts(b:&[u8],n:u32)->bool{let mut l=Lexer::new(b,0);l.whole()==Some(n as u64)}
fn object(b:&[u8],at:usize,length:&dyn Fn(u32)->Option<i64>)->Option<(u32,Obj,u16)>{
    let mut l=Lexer::new(b,at);let n=l.whole()? as u32;let g=l.whole()? as u16;l.skip();if !l.is(b"obj"){return None;}l.i+=3;let v=match l.next(true,0)?{Token::Value(v)=>v,Token::Word(w)=>{return if b[w].starts_with(b"endobj"){Some((n,Obj::Null,g))}else{None};}};l.skip();if !l.is(b"stream"){return Some((n,v,g));}let Obj::Dict(d)=&v else{return Some((n,v,g))};
    let mut s=l.i+6;if b.get(s)==Some(&13){s+=1;if b.get(s)==Some(&10){s+=1;}}else if b.get(s)==Some(&10){s+=1;}let len=match d.get("Length"){Obj::Ref(r)=>length(*r),o=>o.int()}.filter(|x|*x>=0).map(|x|x as usize);let fits=|e:usize|e<=b.len()&&{let mut l=Lexer::new(b,e);while l.b.get(l.i).is_some_and(|c|blank(*c)){l.i+=1;}l.is(b"endstream")||l.is(b"endobj")};
    let e=match len{Some(x) if fits(s+x)=>s+x,_=>{let mut e=find(b,b"endstream",s).unwrap_or(b.len());if e>s&&b[e-1]==10{e-=1;}if e>s&&b[e-1]==13{e-=1;}e}};Some((n,Obj::Stream(Arc::new(Stream{dict:(**d).clone(),data:Data::new(b[s..e].to_vec())})),g))
}
/// This moment as PDF writes it.
pub fn now()->String{use windows_sys::Win32::{Foundation::SYSTEMTIME,System::SystemInformation::GetSystemTime};let mut t:SYSTEMTIME=unsafe{std::mem::zeroed()};unsafe{GetSystemTime(&mut t);}format!("D:{:04}{:02}{:02}{:02}{:02}{:02}Z",t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute,t.wSecond)}
pub fn print(o:&Obj,w:&mut Vec<u8>,gen_:&dyn Fn(u32)->u16){match o{Obj::Null=>w.extend(b"null"),Obj::Bool(b)=>w.extend(if *b{&b"true"[..]}else{b"false"}),Obj::Int(i)=>w.extend(i.to_string().bytes()),Obj::Real(r)=>{let t=format!("{r:.6}");w.extend(t.trim_end_matches('0').trim_end_matches('.').bytes());}Obj::Str(s)=>{if s.iter().all(|c|matches!(c,32..=126)){w.push(b'(');for c in s.iter(){if matches!(c,b'('|b')'|b'\\'){w.push(b'\\');}w.push(*c);}w.push(b')');}else{w.push(b'<');for c in s.iter(){w.extend(format!("{c:02x}").bytes());}w.push(b'>');}}
    Obj::Name(n)=>{w.push(b'/');for c in n.bytes(){if c<=32||c>126||special(c)||c==b'#'{w.extend(format!("#{c:02x}").bytes());}else{w.push(c);}}}Obj::Array(v)=>{w.push(b'[');for (i,x) in v.iter().enumerate(){if i>0{w.push(b' ');}print(x,w,gen_);}w.push(b']');}Obj::Dict(d)=>print_dict(d,w,gen_),Obj::Stream(s)=>print_dict(&s.dict,w,gen_),Obj::Ref(n)=>w.extend(format!("{n} {} R",gen_(*n)).bytes())}}
fn print_dict(d:&Dict,w:&mut Vec<u8>,gen_:&dyn Fn(u32)->u16){w.extend(b"<<");for (k,v) in &d.0{print(&Obj::Name(k.clone()),w,gen_);w.push(b' ');print(v,w,gen_);}w.extend(b">>");}
struct Writer{out:Vec<u8>,at:BTreeMap<u32,(u8,u64,u64)>,lock:Option<Lock>,gens:HashMap<u32,u16>}
impl Writer{
    fn new(v:&str,lock:Option<Lock>)->Self{Self{out:if v.is_empty(){vec![]}else{[format!("%PDF-{v}\n%").as_bytes(),&[0xe2,0xe3,0xcf,0xd3,10]].concat()},at:BTreeMap::new(),lock,gens:HashMap::new()}}
    fn object(&mut self,n:u32,g:u16,o:&Obj){self.at.insert(n,(1,self.out.len() as u64,g as u64));self.out.extend(format!("{n} {g} obj\n").bytes());let sealed;let o=match &self.lock{Some(l)=>{
            // The bytes of a signature are never locked.
            let sig=!o.at("ByteRange").is_null();sealed=if l.strings==Way::Plain{o.clone()}else{let v=each_string(o,&|s|l.on(l.strings,n,g,s));if let (true,Obj::Dict(d))=(sig,&v){let mut d=(**d).clone();d.set("Contents",o.at("Contents").clone());Obj::Dict(Arc::new(d))}else{v}};&sealed}None=>o};let gens=&self.gens;let gen_=|n:u32|gens.get(&n).copied().unwrap_or(0);
        if let Obj::Stream(s)=o{let lock=self.lock.as_ref().filter(|l|l.streams!=Way::Plain&&s.dict.get("Type").as_name()!=Some("XRef")&&(l.meta||s.dict.get("Type").as_name()!=Some("Metadata")));let b=lock.map(|l|l.on(l.streams,n,g,s.data.bytes()));let b=b.as_deref().unwrap_or(s.data.bytes());let mut d=s.dict.clone();d.set("Length",Obj::Int(b.len() as i64));print_dict(&d,&mut self.out,&gen_);self.out.extend(b"\nstream\n");self.out.extend_from_slice(b);self.out.extend(b"\nendstream");}else{print(o,&mut self.out,&gen_);}self.out.extend(b"\nendobj\n");}
    fn groups(&self)->Vec<(u32,Vec<(u8,u64,u64)>)>{let mut o:Vec<(u32,Vec<(u8,u64,u64)>)>=vec![];for (n,v) in &self.at{match o.last_mut(){Some(g) if g.0+g.1.len() as u32==*n=>g.1.push(*v),_=>o.push((*n,vec![*v]))}}o}
    /// The list of objects as a table; `prev`: where the older one is, and the count of objects.
    fn table(mut self,t:&Dict,prev:Option<(usize,u32)>)->Vec<u8>{let x=self.out.len();let size=self.at.keys().next_back().map_or(1,|n|n+1).max(prev.map_or(0,|p|p.1));let mut s=String::from("xref\n");if prev.is_none(){s+="0 1\n0000000000 65535 f \n";}for (n,g) in self.groups(){s+=&format!("{n} {}\n",g.len());for e in g{s+=&format!("{:010} {:05} n \n",e.1,e.2);}}self.out.extend(s.bytes());let mut t=t.clone();t.set("Size",Obj::Int(size as i64));if let Some(p)=prev{t.set("Prev",Obj::Int(p.0 as i64));}self.out.extend(b"trailer\n");let gens=self.gens.clone();print_dict(&t,&mut self.out,&|n|gens.get(&n).copied().unwrap_or(0));self.out.extend(format!("\nstartxref\n{x}\n%%EOF\n").bytes());self.out}
    /// The list of objects as a stream, object `n`.
    fn list(mut self,t:&Dict,n:u32,prev:Option<usize>)->Vec<u8>{let x=self.out.len();self.at.insert(n,(1,x as u64,0));if prev.is_none(){self.at.insert(0,(0,0,65535));}let mut b=vec![];let mut index=vec![];for (a,g) in self.groups(){index.push(Obj::Int(a as i64));index.push(Obj::Int(g.len() as i64));for e in g{b.push(e.0);b.extend(&e.1.to_be_bytes()[3..]);b.extend(&(e.2 as u16).to_be_bytes());}}let mut d=t.clone();d.set("Type",Obj::name("XRef"));d.set("Size",Obj::Int(self.at.keys().next_back().map_or(1,|n|*n as i64+1).max(n as i64+1)));d.set("W",Obj::list(vec![Obj::Int(1),Obj::Int(5),Obj::Int(2)]));d.set("Index",Obj::list(index));if let Some(p)=prev{d.set("Prev",Obj::Int(p as i64));}d.set("Filter",Obj::name("FlateDecode"));let l=self.lock.take();self.object(n,0,&Obj::Stream(Arc::new(Stream{dict:d,data:Data::new(deflate(&b))})));self.lock=l;self.out.extend(format!("startxref\n{x}\n%%EOF\n").bytes());self.out}
}
#[cfg(test)]#[path="pdf_tests.rs"]mod tests;
