//! Everyday text tools: case, dates, sorting, counting and corrections while typing.
use super::*;
use serde::{Deserialize,Serialize};
use windows_sys::Win32::{Foundation::SYSTEMTIME,System::SystemInformation::GetLocalTime};

// ---- case
pub(super) const CASES:[&str;5]=["Sentence case.","lowercase","UPPERCASE","Capitalize Each Word","tOGGLE cASE"];
/// Change capitals of the selection, or of the word at the cursor.
pub(super) unsafe fn case(edit:HWND,n:usize)->bool{unsafe{
    let mut r=selection(edit);let old=r;if r.min==r.max{let Some(raw)=raw_units(edit).ok() else{return false};let word=|u:u16|char::from_u32(u as u32).is_some_and(|c|c.is_alphanumeric()||matches!(c,'\''|'\u{2019}'));let at=(r.min.max(0) as usize).min(raw.len());r.min=(at-raw[..at].iter().rev().take_while(|u|word(**u)).count()) as i32;r.max=(at+raw[at..].iter().take_while(|u|word(**u)).count()) as i32;}
    if r.min==r.max{return false;}let Some(c)=crate::text_control::core(edit) else{return false};let done=c.change_case(r.min.max(0) as usize..r.max as usize,[4,0,1,2,5][n]);if done{crate::text_control::report(edit);}select_range(edit,old.min,old.max);done
}}

// ---- dates
const MONTHS:[&str;12]=["January","February","March","April","May","June","July","August","September","October","November","December"];
const DAYS:[&str;7]=["Sunday","Monday","Tuesday","Wednesday","Thursday","Friday","Saturday"];
fn dates(t:&SYSTEMTIME)->Vec<String>{
    let (y,m,d,h,n)=(t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute);let name=MONTHS[(m.max(1) as usize-1)%12];let half=format!("{}:{n:02} {}",if h%12==0{12}else{h%12},if h<12{"AM"}else{"PM"});
    vec![format!("{d} {name} {y}"),format!("{}, {d} {name} {y}",DAYS[t.wDayOfWeek as usize%7]),format!("{name} {d}, {y}"),format!("{d:02}/{m:02}/{y}"),format!("{m:02}/{d:02}/{y}"),format!("{y}-{m:02}-{d:02}"),format!("{h:02}:{n:02}"),half,format!("{d} {name} {y}, {h:02}:{n:02}")]
}
/// Today in the usual forms.
pub(super) unsafe fn today()->Vec<String>{unsafe{let mut t:SYSTEMTIME=std::mem::zeroed();GetLocalTime(&mut t);dates(&t).into_iter().take(6).collect()}}
pub(super) unsafe fn date(hwnd:HWND,edit:HWND)->bool{unsafe{let mut t:SYSTEMTIME=std::mem::zeroed();GetLocalTime(&mut t);let v=dates(&t);let Some(n)=dropdown::simple(hwnd,&v.iter().map(String::as_str).collect::<Vec<_>>(),None,Some(Cmd::DateTime)) else{return false};send(edit,0xc2,1,wide(&v[n]).as_ptr() as isize);true}}

// ---- counting
pub(super) struct Counted{pub words:usize,pub letters:usize,pub all:usize,pub paragraphs:usize}
pub(super) fn counted(units:&[u16])->Counted{
    let t:String=String::from_utf16_lossy(units).chars().map(|c|if matches!(c,'\u{7}'|'\u{fff9}'|'\u{fffb}'|'\u{fffc}'|'\u{c}'){'\r'}else{c}).collect();
    Counted{words:t.split_whitespace().count(),letters:t.chars().filter(|c|!c.is_whitespace()).count(),all:t.chars().filter(|c|!matches!(c,'\r'|'\n')).count(),paragraphs:t.split('\r').filter(|p|!p.trim().is_empty()).count()}
}
pub(super) unsafe fn count_box(hwnd:HWND,s:&mut State){unsafe{
    ensure_pages(s);let Some(raw)=raw_units(s.edit).ok() else{return};let r=selection(s.edit);let show=|c:&Counted|format!("Words: {}\nCharacters without spaces: {}\nCharacters with spaces: {}\nParagraphs: {}",c.words,c.letters,c.all,c.paragraphs);let all=counted(&raw);
    let mut t=format!("Whole document\nPages: {}\n{}\nReading time: about {} min",s.pages.len().max(1),show(&all),all.words.div_ceil(230).max(1));if r.max>r.min&&let Some(v)=raw.get(r.min as usize..(r.max as usize).min(raw.len())){t=format!("Selected text\n{}\n\n{t}",show(&counted(v)));}
    MessageBoxW(hwnd,wide(&t).as_ptr(),wide("Word count").as_ptr(),MB_OK);
}}

// ---- sorting
/// Order for people: numbers by value, words without regard to capitals, empty entries last.
pub(super) fn order(a:&str,b:&str)->std::cmp::Ordering{use std::cmp::Ordering::*;let (a,b)=(a.trim(),b.trim());match (a.is_empty(),b.is_empty()){(true,true)=>return Equal,(true,_)=>return Greater,(_,true)=>return Less,_=>{}}
    match (crate::charts::number(a),crate::charts::number(b)){(Some(x),Some(y))=>x.total_cmp(&y),(Some(_),None)=>Less,(None,Some(_))=>Greater,_=>a.to_lowercase().cmp(&b.to_lowercase()).then_with(||a.cmp(b))}}
/// Sort `list` by a text; empty entries stay last in both directions.
pub(super) fn sorted<T>(list:&mut [T],down:bool,key:impl Fn(&T)->String){list.sort_by(|a,b|{let (a,b)=(key(a),key(b));let o=order(&a,&b);if down&&!a.trim().is_empty()&&!b.trim().is_empty(){o.reverse()}else{o}});}
fn words_of(p:&Paragraph)->String{p.runs.iter().map(|r|r.text.as_str()).collect()}
pub(super) unsafe fn sort(s:&mut State,down:bool)->io::Result<()>{unsafe{
    let bad=|t:&str|io::Error::other(t.to_owned());let edit=s.edit;let raw=raw_units(edit)?;let r=selection(edit);if r.min==r.max{return Err(bad("Select the paragraphs to sort first."));}
    let mut places=vec![];let mut i=0;while i<raw.len(){if raw[i]==65529{while i<raw.len()&&raw[i]!=65531{i+=1;}i+=2;continue;}let from=i;while i<raw.len()&&raw[i]!=13{i+=1;}places.push((from,i));i+=1;}
    let (a,b)=(r.min as usize,r.max as usize);let inside:Vec<usize>=places.iter().enumerate().filter(|(_,p)|p.1>=a&&p.0<b).map(|v|v.0).collect();let (Some(&first),Some(&last))=(inside.first(),inside.last()) else{return Err(bad("Use Sort on the Table tab for tables."))};
    if inside.len()<2{return Err(bad("Select two or more paragraphs."));}let (from,to)=(places[first].0,places[last].1);if raw[from..to].contains(&65529){return Err(bad("Use Sort on the Table tab for tables."));}
    let d=extract(edit)?;let mut list=d.paragraphs.get(first..=last).ok_or_else(||bad("These paragraphs cannot be sorted."))?.to_vec();let old=list.clone();let start=list[0].page_break_before;for p in &mut list{p.page_break_before=false;}sorted(&mut list,down,words_of);list[0].page_break_before=start;if list==old{return std::result::Result::Ok(());}
    let want:Vec<String>=list.iter().map(words_of).collect();let n=d.paragraphs.len();let new=Document{paragraphs:list,..Document::default()};select_range(edit,from as i32,to as i32);
    let done=insert_doc(edit,&new).and_then(|_|{let mut now=extract(edit)?;if now.paragraphs.len()==n+1{let at=selection(edit).max;if raw_units(edit)?.get(at as usize)==Some(&13){select_range(edit,at,at+1);}else{select_range(edit,at-1,at);}send(edit,0xc2,1,wide("").as_ptr() as isize);now=extract(edit)?;}
        if now.paragraphs.len()==n&&now.paragraphs[first..=last].iter().map(words_of).eq(want.iter().cloned()){std::result::Result::Ok(())}else{Err(bad("These paragraphs cannot be sorted."))}});
    if let Err(e)=done{for _ in 0..2{if raw_units(edit)?==raw{break;}send(edit,EM_UNDO,0,0);}select_range(edit,r.min,r.max);return Err(e);}select_range(edit,from as i32,to as i32);s.dirty=true;std::result::Result::Ok(())
}}

// ---- corrections while typing
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]pub(super) struct Auto{pub spelling:bool,pub capitals:bool,pub quotes:bool,pub signs:bool,pub lists:bool}
impl Default for Auto{fn default()->Self{Self{spelling:true,capitals:true,quotes:true,signs:true,lists:true}}}
thread_local!{static AUTO:std::cell::Cell<Option<Auto>>=const{std::cell::Cell::new(None)};}
#[cfg(not(test))]fn file()->Option<PathBuf>{std::env::var_os("LOCALAPPDATA").map(|p|PathBuf::from(p).join("RustOfficeSuite").join("autocorrect.json"))}
#[cfg(test)]fn file()->Option<PathBuf>{None}
fn auto()->Auto{AUTO.with(|a|a.get().unwrap_or_else(||{let v=file().and_then(|f|fs::read(f).ok()).filter(|b|b.len()<4096).and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();a.set(Some(v));v}))}
pub(super) unsafe fn options(hwnd:HWND)->Option<String>{unsafe{
    let a=auto();let v=forms::ask(hwnd,"Corrections while typing","Ctrl+Z takes back a single correction.",&[forms::Field::Check("Fix common typing mistakes",a.spelling),forms::Field::Check("Start sentences with a capital",a.capitals),forms::Field::Check("Curly quotation marks",a.quotes),forms::Field::Check("Signs: (c), ->, 1/2 and dashes",a.signs),forms::Field::Check("Lists from \u{201c}* \u{201d} and \u{201c}1. \u{201d}",a.lists)])?;
    let on=|i:usize|v[i]=="1";let a=Auto{spelling:on(0),capitals:on(1),quotes:on(2),signs:on(3),lists:on(4)};AUTO.with(|c|c.set(Some(a)));let saved=file().is_none_or(|f|f.parent().is_some_and(|d|fs::create_dir_all(d).is_ok())&&serde_json::to_vec(&a).is_ok_and(|b|docx::atomic_write(&f,&b).is_ok()));Some(if saved{"Corrections changed."}else{"Corrections changed for now; the setting could not be stored."}.into())
}}
const FIXES:&[(&str,&str)]=&[("teh","the"),("hte","the"),("adn","and"),("nad","and"),("taht","that"),("thsi","this"),("tihs","this"),("waht","what"),("whcih","which"),("wich","which"),("wiht","with"),("woudl","would"),("coudl","could"),("shoudl","should"),("becuase","because"),("becasue","because"),("beacuse","because"),("recieve","receive"),("recieved","received"),("beleive","believe"),("seperate","separate"),("seperately","separately"),("definately","definitely"),("occured","occurred"),("occurence","occurrence"),("untill","until"),("tommorow","tomorrow"),("tomorow","tomorrow"),("goverment","government"),("enviroment","environment"),("wierd","weird"),("freind","friend"),("thier","their"),("peopel","people"),("poeple","people"),("abotu","about"),("alot","a lot"),("jsut","just"),("knwo","know"),("liek","like"),("mkae","make"),("sicne","since"),("tahn","than"),("yuo","you"),("yoru","your"),("adress","address"),("accomodate","accommodate"),("acheive","achieve"),("begining","beginning"),("calender","calendar"),("commitee","committee"),("diferent","different"),("existance","existence"),("foriegn","foreign"),("grammer","grammar"),("immediatly","immediately"),("independant","independent"),("knowlege","knowledge"),("neccessary","necessary"),("necesary","necessary"),("noticable","noticeable"),("publically","publicly"),("refered","referred"),("succesful","successful"),("successfull","successful"),("suprise","surprise"),("truely","truly"),("usefull","useful"),("dont","don\u{2019}t"),("doesnt","doesn\u{2019}t"),("didnt","didn\u{2019}t"),("isnt","isn\u{2019}t"),("wasnt","wasn\u{2019}t"),("couldnt","couldn\u{2019}t"),("wouldnt","wouldn\u{2019}t"),("shouldnt","shouldn\u{2019}t")];
const SIGNS:&[(&str,&str)]=&[("(c)","\u{a9}"),("(r)","\u{ae}"),("(tm)","\u{2122}"),("->","\u{2192}"),("-->","\u{2192}"),("<-","\u{2190}"),("<--","\u{2190}"),("<->","\u{2194}"),("=>","\u{21d2}"),("...","\u{2026}"),("--","\u{2013}"),("1/2","\u{bd}"),("1/4","\u{bc}"),("3/4","\u{be}")];
const SHORT:&[&str]=&["e.g.","i.e.","etc.","vs.","mr.","mrs.","ms.","dr.","prof.","st.","no.","approx.","ca.","cf.","al.","fig.","inc.","ltd.","co.","jr.","sr.","a.m.","p.m."];
#[derive(Debug,PartialEq)]pub(super) enum Change{None,/// Characters before the typed one to replace, and what comes instead.
    Text(usize,String),/// The typed sign itself changes.
    Sign(char),List(u16)}
/// What to correct after `typed`; `before` is the text of the paragraph up to it.
pub(super) fn correct(a:Auto,before:&str,typed:char,list:bool)->Change{
    if matches!(typed,'"'|'\''){if !a.quotes{return Change::None;}let open=before.chars().last().is_none_or(|c|c.is_whitespace()||"([{\u{2013}\u{2014}/\u{201c}\u{2018}".contains(c));return Change::Sign(match (typed,open){('"',true)=>'\u{201c}',('"',_)=>'\u{201d}',(_,true)=>'\u{2018}',_=>'\u{2019}'});}
    if typed==' '&&a.lists&&!list{match before{"*"|"-"=>return Change::List(1),"1."|"1)"=>return Change::List(2),_=>{}}}
    if !(typed==' '||typed=='\r'||",.;:!?)".contains(typed)){return Change::None;}
    let token=before.rsplit(char::is_whitespace).next().unwrap_or("");if token.is_empty()||token.contains("://")||token.contains('@')||token.contains('\\'){return Change::None;}
    if a.signs&&(typed==' '||typed=='\r')&&let Some(v)=SIGNS.iter().find(|v|v.0==token.to_lowercase()){return Change::Text(token.chars().count(),v.1.into());}
    let word:String={let mut v:Vec<char>=token.chars().rev().take_while(|c|c.is_alphabetic()||matches!(c,'\''|'\u{2019}')).collect();v.reverse();v.into_iter().collect()};if word.is_empty(){return Change::None;}let n=word.chars().count();let head:String={let c=before.chars().count();before.chars().take(c-n).collect()};
    // Parts of codes and addresses such as v2.beta stay as they are.
    if head.chars().last().is_some_and(|c|!c.is_whitespace()&&!"([{\"\u{201c}\u{2018}'\u{2013}\u{2014}-/".contains(c)){return Change::None;}let mut new=word.clone();
    if a.spelling{if let Some(v)=FIXES.iter().find(|v|v.0==word.to_lowercase()){let mut c=v.1.chars();new=if word.chars().all(char::is_uppercase)&&n>1{v.1.to_uppercase()}else if word.starts_with(char::is_uppercase){c.next().map(|f|f.to_uppercase().collect::<String>()+c.as_str()).unwrap_or_default()}else{v.1.into()};}
        else if word=="i"&&typed!='.'&&typed!=')'{new="I".into();}
        else{let c:Vec<char>=word.chars().collect();if n>3&&c[0].is_uppercase()&&c[1].is_uppercase()&&c[2..].iter().all(|c|c.is_lowercase()){new=std::iter::once(c[0]).chain(c[1].to_lowercase()).chain(c[2..].iter().copied()).collect();}}}
    if a.capitals&&typed!='.'&&typed!=')'&&new.chars().all(|c|c.is_lowercase()||c=='\u{2019}'){let h=head.trim_end_matches(|c:char|"([\"\u{201c}\u{2018}'".contains(c));let t=h.trim_end();let start=if t.is_empty(){h.is_empty()&&(n>1||new=="a")}else{h.len()>t.len()&&t.trim_end_matches(|c:char|"\"\u{201d}\u{2019})".contains(c)).ends_with(['.','!','?'])&&{let last=t.rsplit(char::is_whitespace).next().unwrap_or("").to_lowercase();let one=last.trim_start_matches('(').trim_end_matches('.');!SHORT.contains(&last.trim_start_matches('('))&&one.chars().count()!=1&&!last.ends_with("..")}};
        if start{let mut c=new.chars();new=c.next().map(|f|f.to_uppercase().collect::<String>()+c.as_str()).unwrap_or_default();}}
    if new==word{Change::None}else{Change::Text(n,new)}
}
#[repr(C,packed(4))]struct TextRange{range:Range,text:*mut u16}
unsafe fn piece(edit:HWND,min:i32,max:i32)->Vec<u16>{unsafe{if max<=min{return vec![];}let mut b=vec![0u16;(max-min) as usize+2];let mut t=TextRange{range:Range{min,max},text:b.as_mut_ptr()};let n=send(edit,WM_USER+75,0,&mut t as *mut _ as isize).max(0) as usize;b.truncate(n);b}}
/// A character was typed into the text control.
pub(super) unsafe fn typed(s:&mut State,c:u16){unsafe{
    let a=auto();let Some(ch)=char::from_u32(c as u32) else{return};if !(ch==' '||ch=='\r'||",.;:!?)\"'".contains(ch)){return;}let edit=s.edit;let r=selection(edit);if r.min!=r.max||r.min<1{return;}
    let at=r.min-1;let mut raw=piece(edit,(at-400).max(0),r.min);if raw.pop()!=Some(if ch=='\r'{13}else{c}){return;}let cut=raw.iter().rposition(|u|matches!(*u,13|7|11|12|65529|65531));let whole=cut.is_some()||at<=400;let from=cut.map_or(0,|i|i+1);let mut before=String::from_utf16_lossy(&raw[from..]);if !whole{before.insert(0,'x');}
    let old=at-(raw.len()-from) as i32;let mut p=pf();send(edit,EM_GETPARAFORMAT,0,&mut p as *mut _ as isize);
    match correct(a,&before,ch,p.numbering!=0||p.reserved&0x4000!=0){Change::None=>{},
        Change::Sign(q)=>{select_range(edit,at,at+1);send(edit,0xc2,1,wide(&q.to_string()).as_ptr() as isize);select_range(edit,at+1,at+1);}
        Change::Text(n,t)=>{let n=before.chars().rev().take(n).map(char::len_utf16).sum::<usize>() as i32;select_range(edit,at-n,at);send(edit,0xc2,1,wide(&t).as_ptr() as isize);let to=r.min-n+t.encode_utf16().count() as i32;select_range(edit,to,to);}
        Change::List(k)=>{select_range(edit,old,r.min);send(edit,0xc2,1,wide("").as_ptr() as isize);let mut f=pf();f.mask=0x0000e027;f.numbering=k;f.numbering_style=0x200;f.numbering_start=1;f.numbering_tab=360;f.start=360;f.offset=360;send(edit,EM_SETPARAFORMAT,0,&f as *const _ as isize);}
    }
}}
/// A click on a tick box turns its tick on or off.
pub(super) unsafe fn tick(s:&mut State,lp:LPARAM)->bool{unsafe{
    let edit=s.edit;let r=selection(edit);if r.min!=r.max||crate::text_control::core(edit).is_some_and(|c|[r.min,r.min-1].iter().any(|i|*i>=0&&(*i as usize)<c.s.len()&&c.s.look(*i as usize).field.is_some())){return false;}let x=lp as i16 as i32;let y=(lp>>16) as i16 as i32;for at in [r.min,r.min-1]{if at<0{continue;}let Some(new)=(match piece(edit,at,at+1).first(){Some(0x2610)=>Some("\u{2611}"),Some(0x2611|0x2612)=>Some("\u{2610}"),_=>None}) else{continue};
        let (a,b)=(pages::at(edit,at),pages::at(edit,at+1));if x<a.x||b.y==a.y&&x>=b.x||y<a.y{continue;}select_range(edit,at,at+1);send(edit,0xc2,1,wide(new).as_ptr() as isize);select_range(edit,at+1,at+1);s.dirty=true;return true;}false
}}
#[cfg(test)]mod tests{use super::*;
#[test]fn corrections(){
    let a=Auto::default();let t=|b:&str,c:char|correct(a,b,c,false);let text=|n:usize,s:&str|Change::Text(n,s.into());
    assert_eq!(t("I saw teh",' '),text(3,"the"));assert_eq!(t("Teh",' '),text(3,"The"));assert_eq!(t("hello",' '),text(5,"Hello"));assert_eq!(t("Done. next",' '),text(4,"Next"));assert_eq!(t("and i",' '),text(1,"I"));assert_eq!(t("THis",' '),text(4,"This"));assert_eq!(t("\u{201c}hello",','),text(5,"Hello"));
    for (b,c) in [("See e.g. this",' '),("www.site",' '),("mail me@home.com",' '),("The DVDs",' '),("J. smith",' '),("wait... what",' '),("Version 2.beta",' '),("Hello",'x'),("i",'.'),("b",')'),("The PCs",' ')]{assert_eq!(t(b,c),Change::None,"{b}");}
    assert_eq!(t("(c)",' '),text(3,"\u{a9}"));assert_eq!(t("Add 1/2",' '),text(3,"\u{bd}"));assert_eq!(t("a --",' '),text(2,"\u{2013}"));assert_eq!(t("She said ",'"'),Change::Sign('\u{201c}'));assert_eq!(t("don",'\''),Change::Sign('\u{2019}'));
    assert_eq!(t("*",' '),Change::List(1));assert_eq!(t("1.",' '),Change::List(2));assert_eq!(correct(a,"1.",' ',true),Change::None);assert_eq!(correct(Auto{spelling:false,capitals:false,quotes:false,signs:false,lists:false},"teh",' ',false),Change::None);
}
#[test]fn order_and_counts(){let mut v=vec!["10","9","apple","","Banana","1,000"];sorted(&mut v,false,|s|s.to_string());assert_eq!(v,["9","10","1,000","apple","Banana",""]);sorted(&mut v,true,|s|s.to_string());assert_eq!(v,["Banana","apple","1,000","10","9",""]);
    let c=counted(&"One two\rThree\r\r".encode_utf16().collect::<Vec<_>>());assert_eq!((c.words,c.letters,c.all,c.paragraphs),(3,11,12,2));let t=SYSTEMTIME{wYear:2026,wMonth:12,wDayOfWeek:1,wDay:28,wHour:0,wMinute:5,wSecond:0,wMilliseconds:0};let d=dates(&t);assert!(d.contains(&"Monday, 28 December 2026".into())&&d.contains(&"12:05 AM".into())&&d.contains(&"2026-12-28".into()));}
#[test]fn tools_in_the_text_control(){unsafe{
    let h=create(null_mut(),false,None,false);let s=&mut *tabs::state(h);let text=|s:&State|String::from_utf16_lossy(&text_units(s.edit).unwrap());let load=|s:&mut State,t:&str|{load_document(s.edit,&Document::from_text(t)).unwrap();s.pages.clear();};
    load(s,"hello big world. next one");select_range(s.edit,0,25);for (n,want) in ["Hello big world. Next one","hello big world. next one","HELLO BIG WORLD. NEXT ONE","Hello Big World. Next One","hELLO bIG wORLD. nEXT oNE"].iter().enumerate(){assert!(case(s.edit,n));assert_eq!(text(s),*want);}select_range(s.edit,8,8);assert!(case(s.edit,2));assert_eq!(text(s),"hELLO BIG wORLD. nEXT oNE");
    let mut d=Document::from_text("Title\npear\nApple\nfig\nEnd");d.paragraphs[2].runs[0].style.bold=true;d.paragraphs[2].align=Align::Center;load_document(s.edit,&d).unwrap();select_range(s.edit,6,18);sort(s,false).unwrap();let e=extract(s.edit).unwrap();assert_eq!(e.paragraphs.iter().map(words_of).collect::<Vec<_>>(),["Title","Apple","fig","pear","End"]);assert!(e.paragraphs[1].runs[0].style.bold&&e.paragraphs[1].align==Align::Center&&!e.paragraphs[2].runs[0].style.bold&&e.paragraphs[2].align!=Align::Center);
    sort(s,true).unwrap();assert_eq!(extract(s.edit).unwrap().paragraphs.iter().map(words_of).collect::<Vec<_>>(),["Title","pear","fig","Apple","End"]);let all=raw_units(s.edit).unwrap().len() as i32;select_range(s.edit,0,all);sort(s,false).unwrap();assert_eq!(extract(s.edit).unwrap().paragraphs.iter().map(words_of).collect::<Vec<_>>(),["Apple","End","fig","pear","Title"]);
    load(s,"");let edit=s.edit;let p=tabs::state(h);for c in "teh cat said \"hi\" -> i".encode_utf16(){send(edit,WM_CHAR,c as usize,0);}send(edit,WM_CHAR,32,0);assert_eq!(text(&*p),"The cat said \u{201c}hi\u{201d} \u{2192} I ");
    (*p).loading=false;load(&mut *p,"");for c in "* one".encode_utf16(){send(edit,WM_CHAR,c as usize,0);}let e=extract(edit).unwrap();assert_eq!(e.paragraphs[0].list,ListKind::Bullet);assert_eq!(words_of(&e.paragraphs[0]),"one");
    load(&mut *p,"\u{2610} Task");select_range(edit,0,0);let (a,b)=(pages::at(edit,0),pages::at(edit,1));let at=(((a.y+8) as isize)<<16)|((a.x+(b.x-a.x)/2) as isize&0xffff);assert!(tick(&mut *p,at));assert!(text(&*p).starts_with('\u{2611}'));select_range(edit,0,0);assert!(tick(&mut *p,at));assert!(text(&*p).starts_with('\u{2610}'));
    load(&mut *p,"Cat cat category");let w=|t:&str|{let v=wide(t);SetWindowTextW((*p).find,v.as_ptr());};w("cat");let hits=|flags:u32|{(*p).find_flags=flags;select_range(edit,0,0);let mut v=vec![];for _ in 0..4{search_action(&mut *p,Cmd::FindNext);let r=selection(edit);if v.contains(&r.min){break;}v.push(r.min);}v};assert_eq!(hits(0),[0,4,8]);assert_eq!(hits(4),[4,8]);assert_eq!(hits(2),[0,4]);assert_eq!(hits(6),[4]);
    (*p).dirty=false;DestroyWindow(h);
}}
}
