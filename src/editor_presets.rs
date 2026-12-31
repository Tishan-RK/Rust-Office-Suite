use super::*;
use serde::{Deserialize,Serialize};
pub(super) const NAMES:[&str;11]=["Normal","Title","Heading 1","Heading 2","Heading 3","Heading 4","Heading 5","Heading 6","Heading 7","Heading 8","Heading 9"];

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Preset{
 pub font:String,pub size:u16,pub bold:bool,pub italic:bool,pub underline:bool,pub strike:bool,pub color:u32,
 pub align:u16,pub before:i32,pub after:i32,pub line:i32,
}
impl Preset{
 pub fn valid(&self)->bool{!self.font.trim().is_empty()&&self.font.encode_utf16().count()<=31&&!self.font.chars().any(char::is_control)&&(12..=192).contains(&self.size)&&self.color<=0xffffff&&(1..=4).contains(&self.align)&&(0..=2880).contains(&self.before)&&(0..=2880).contains(&self.after)&&(120..=720).contains(&self.line)}
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(super) struct Bank{entries:Vec<Option<Preset>>}
impl Default for Bank{fn default()->Self{Self{entries:vec![None;NAMES.len()]}}}
impl Bank{
 pub fn valid(&self)->bool{self.entries.len()==NAMES.len()&&self.entries.iter().flatten().all(Preset::valid)}
 pub fn get(&self,n:usize)->Option<&Preset>{self.entries.get(n).and_then(Option::as_ref)}
 pub fn update(&mut self,n:usize,p:Option<Preset>)->bool{if n>=NAMES.len()||p.as_ref().is_some_and(|p|!p.valid()){return false;}self.entries[n]=p;true}
 pub fn load()->Self{
  #[cfg(test)]{Self::default()}
  #[cfg(not(test))]{profile_path().and_then(|path|read(&path).ok()).unwrap_or_default()}
 }
 pub fn save(&self)->io::Result<()>{
  #[cfg(test)]{std::result::Result::Ok(())}
  #[cfg(not(test))]{let path=profile_path().ok_or_else(||io::Error::other("Local AppData unavailable"))?;fs::create_dir_all(path.parent().unwrap())?;write(&path,self)}
 }
}
#[cfg(not(test))]fn profile_path()->Option<PathBuf>{std::env::var_os("LOCALAPPDATA").map(|p|PathBuf::from(p).join("RustOfficeSuite").join("style-presets.json"))}
fn read(path:&Path)->io::Result<Bank>{
 if fs::metadata(path)?.len()>65536{return Err(io::Error::other("Style profile exceeds limit"));}let b:Bank=serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)?;if b.valid(){std::result::Result::Ok(b)}else{Err(io::Error::other("Invalid style preset profile"))}
}
fn write(path:&Path,bank:&Bank)->io::Result<()>{if !bank.valid(){return Err(io::Error::other("Invalid style preset"));}docx::atomic_write(path,&serde_json::to_vec_pretty(bank).map_err(io::Error::other)?)}
pub(super) unsafe fn capture(edit:HWND)->io::Result<Preset>{unsafe{
 let f=char_fmt(edit);let mask=CFM_FACE|CFM_SIZE|CFM_COLOR|CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE;
 if f.mask&mask!=mask{return Err(io::Error::other("Place the caret in text with uniform formatting before capturing."));}
 let s=from_cf(&f);let mut p=pf();send(edit,EM_GETPARAFORMAT,0,&mut p as *mut _ as isize);
 let line=match p.line_rule{1=>360,2=>480,5=>(p.line*12).clamp(120,720),_=>240};
 let out=Preset{font:s.font,size:s.size,bold:s.bold,italic:s.italic,underline:s.underline,strike:s.strike,color:s.color,align:p.alignment.clamp(1,4),before:p.before.clamp(0,2880),after:p.after.clamp(0,2880),line};
 if out.valid(){std::result::Result::Ok(out)}else{Err(io::Error::other("Unsupported selection format"))}
}}
pub(super) unsafe fn apply(edit:HWND,n:usize,bank:&Bank){unsafe{
 apply_heading(edit,n);
 let Some(p)=bank.get(n)else{return;};
 let old=selection(edit);let units=raw_units(edit).unwrap_or_default();let start=(0..old.min.max(0) as usize).rev().find(|&i|units.get(i).is_some_and(|u|matches!(*u,13|7|65529|65531))).map(|i|i+1).unwrap_or(0);
 let end=(old.max.max(0) as usize..units.len()).find(|&i|matches!(units[i],13|7|65529|65531)).unwrap_or(units.len());select_range(edit,start as i32,end as i32);
 authored_font(edit,&p.font);let mut f=cf();f.mask=CFM_FACE|CFM_SIZE|CFM_COLOR|CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE;f.height=p.size as i32*10;f.effects=(p.bold as u32)*CFM_BOLD|(p.italic as u32)*CFM_ITALIC|(p.underline as u32)*CFM_UNDERLINE|(p.strike as u32)*CFM_STRIKE;f.color=rgb(p.color);for(d,v)in f.face.iter_mut().zip(wide(&p.font)){*d=v;}send(edit,EM_SETCHARFORMAT,1,&f as *const _ as isize);
 let mut para=pf();para.mask=8|0xc0|0x100;para.alignment=p.align;para.before=p.before;para.after=p.after;para.line_rule=5;para.line=(p.line+6)/12;send(edit,EM_SETPARAFORMAT,0,&para as *const _ as isize);select_range(edit,old.min,old.max);
}}
pub(super) fn draw(c:&Canvas,s:&mut State,top:i32,h:i32,toolbar:u32,ink:u32,muted:u32,soft:u32){
 c.box_fill(0,top,250,(h-top-33).max(1),toolbar,0);c.label(16,top+7,168,32,"Styles",18,ink,true,false);button(c,s,192,top+9,42,28,"Close",Cmd::StylePanel,soft,muted,false);
 c.label(16,top+40,218,20,"Apply a paragraph preset",11,muted,false,false);
 let mut pfm=pf();unsafe{send(s.edit,EM_GETPARAFORMAT,0,&mut pfm as *mut _ as isize);}let level=heading_level(pfm.style);let size=unsafe{from_cf(&char_fmt(s.edit)).size};
 let step=((h-top-166)/6).clamp(25,42);let height=step-4;
 for (i,name) in NAMES.iter().enumerate(){let x=16+(i%2) as i32*111;let y=top+64+(i/2) as i32*step;let cmd=Cmd::StylePick(i);let preset=s.presets.get(i);let active=match i{0=>level==0&&size<=32,1=>level==0&&size>32,_=>level as usize==i-1};let tint=if active{if s.dark{0x30445c}else{0xe1edff}}else if s.hover==Some(cmd){blend(soft,ink,8)}else{soft};
 c.box_fill(x,y,106,height,tint,5);let size=preset.map(|p|(p.size as i32/2).clamp(11,17)).unwrap_or(if i==1{17}else if i==2{15}else{12});c.label(x+4,y,98,height,name,size,ink,preset.map(|p|p.bold).unwrap_or(i!=0),true);if preset.is_some(){c.circle(x+96,y+3,5,0x4986de);}s.hits.push((c.rect(x,y,106,height),cmd));}
 let y=h-99;button(c,s,16,y,218,27,"Capture current formatting",Cmd::StyleCapture,soft,ink,false);button(c,s,16,y+32,218,27,"Reset a preset",Cmd::StyleReset,soft,ink,false);
}
#[cfg(test)]#[test]fn profile_roundtrip_and_bounds(){
 let temp=std::env::temp_dir().join(format!("office-style-test-{}.json",std::process::id()));let mut b=Bank::default();
 let p=Preset{font:"Calibri".into(),size:32,bold:true,italic:false,underline:false,strike:false,color:0x223344,align:3,before:120,after:240,line:360};
 assert!(b.update(2,Some(p.clone())));assert!(!b.update(11,Some(p.clone())));let mut invalid=p.clone();invalid.size=500;assert!(!b.update(2,Some(invalid)));write(&temp,&b).unwrap();assert_eq!(read(&temp).unwrap(),b);fs::remove_file(temp).unwrap();assert!(b.update(2,None));assert!(b.get(2).is_none());
}

