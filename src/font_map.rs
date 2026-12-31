// Authored font metadata is independent of the native renderer. An imported
// run carries all supported explicit script font settings. This is a staged
// logical range ledger, not a complete OOXML style/theme or undo model.
use crate::docx::{Document,Style,ScriptFonts};
use std::{cell::RefCell,collections::{HashMap,VecDeque},io};
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct FontSpec{pub font:String,pub scripts:ScriptFonts}
impl FontSpec{fn from_style(s:&Style)->Self{Self{font:s.font.clone(),scripts:s.script_fonts.clone()}}pub fn named(name:&str)->Self{Self{font:name.into(),scripts:ScriptFonts::default()}}pub fn apply(&self,s:&mut Style){s.font=self.font.clone();s.script_fonts=self.scripts.clone();}}
#[derive(Clone)]
pub struct Snapshot{pub raw:Vec<u16>,pub tags:Vec<u32>}
pub struct Ledger{fonts:Vec<FontSpec>,current:Snapshot,history:VecDeque<Snapshot>,typing:Option<(usize,u32)>,invalid:bool,font_edited:bool}
#[derive(Clone)]
pub struct View{fonts:Vec<FontSpec>,tags:Vec<u32>}
impl View{pub fn style(&self,at:usize,s:&mut Style){if let Some(f)=self.tags.get(at).and_then(|i|self.fonts.get(*i as usize)){f.apply(s);}}pub fn end(&self,start:usize,end:usize)->usize{let Some(id)=self.tags.get(start)else{return end;};self.tags[start..end.min(self.tags.len())].iter().position(|v|v!=id).map(|i|start+i).unwrap_or(end)}}
fn marker(v:u16)->bool{matches!(v,0xffff|13|7|65529|65531)}
fn tag(fonts:&mut Vec<FontSpec>,f:FontSpec)->u32{if let Some(i)=fonts.iter().position(|v|*v==f){i as u32}else{fonts.push(f);(fonts.len()-1)as u32}}
impl Ledger{
 pub fn new(doc:&Document,raw:Vec<u16>)->io::Result<Self>{
  let mut fonts=vec![FontSpec::named("Calibri")];let mut predicted=Vec::new();let mut ids=Vec::new();
  let mut para=|p:&crate::docx::Paragraph|{for (i,r) in p.runs.iter().enumerate(){let id=tag(&mut fonts,FontSpec::from_style(&r.style));let text=if r.style.image.is_some(){"\u{fffc}".to_string()}else{crate::docx::displayed(&p.runs,i)};for u in text.encode_utf16(){let u=if u==10{11}else{u};if !marker(u){predicted.push(u);ids.push(id);}}}};
  for i in 0..=doc.paragraphs.len(){for t in doc.tables.iter().filter(|t|t.at==i){for r in &t.rows{for c in &r.cells{for p in &c.paragraphs{para(p);}}}}if let Some(p)=doc.paragraphs.get(i){para(p);}}
  let mut tags=Vec::with_capacity(raw.len());let mut pos=0;for &v in &raw{if marker(v){tags.push(*tags.last().unwrap_or(&0));}else{if predicted.get(pos)!=Some(&v){return Err(io::Error::other("Authored font map cannot align imported text safely."));}tags.push(ids[pos]);pos+=1;}}if pos!=predicted.len(){return Err(io::Error::other("Authored font map has unmatched imported text."));}
  Ok(Self{fonts,current:Snapshot{raw,tags},history:VecDeque::new(),typing:None,invalid:false,font_edited:false})
 }
 fn remember(&mut self){let total=self.history.iter().map(|v|v.raw.len()).sum::<usize>();if total+self.current.raw.len()>2_000_000||self.history.len()>=24{self.history.pop_front();}self.history.push_back(self.current.clone());}
 pub fn sync(&mut self,raw:Vec<u16>){
  if raw==self.current.raw{return;}if self.invalid{return;}
  // Text undo/redo restores known logical font assignments. When a repeated
  // text edit has no unambiguous range, refuse saving rather than reassign
  // original font metadata to the wrong characters.
  if let Some(old)=self.history.iter().rev().find(|v|v.raw==raw).cloned(){if self.history.iter().filter(|v|v.raw==raw).any(|v|v.tags!=old.tags){self.invalid=true;return;}self.remember();self.current=old;self.typing=None;return;}
  let old=&self.current.raw;let lo=old.iter().zip(&raw).take_while(|(a,b)|a==b).count();let suffix=old.iter().rev().zip(raw.iter().rev()).take_while(|(a,b)|a==b).count();let hi=old.len()-suffix.min(old.len()-lo).min(raw.len()-lo);let new_hi=raw.len()-(old.len()-hi);
  let earliest=old.len().saturating_sub(suffix).min(raw.len().saturating_sub(suffix));if earliest<lo&&hi>0{let tags=&self.current.tags[earliest.min(hi)..hi];if tags.windows(2).any(|v|v[0]!=v[1]){self.invalid=true;return;}}
  let id=self.typing.filter(|(p,_)|*p==lo).map(|(_,id)|id).or_else(||self.current.tags.get(lo).copied().filter(|_|hi>lo)).or_else(||lo.checked_sub(1).and_then(|i|self.current.tags.get(i).copied())).or_else(||self.current.tags.get(lo).copied()).unwrap_or(0);
  let mut tags=self.current.tags[..lo].to_vec();tags.extend(std::iter::repeat_n(id,new_hi-lo));tags.extend_from_slice(&self.current.tags[hi..]);self.remember();self.current=Snapshot{raw,tags};self.typing=None;
 }
 pub fn apply(&mut self,from:usize,to:usize,f:FontSpec){
  self.font_edited=true;
  if from>to||to>self.current.tags.len(){self.invalid=true;return;}
  // Changing a font face must not reset the separately authored complex-script size.
  if from==to{
   let old=self.current.tags.get(from).or_else(||from.checked_sub(1).and_then(|i|self.current.tags.get(i))).and_then(|id|self.fonts.get(*id as usize));
   let mut spec=f;if spec.scripts.cs_size.is_none(){spec.scripts.cs_size=old.and_then(|o|o.scripts.cs_size);}
   self.typing=Some((from,tag(&mut self.fonts,spec)));
  }else{
   let mut assigned=HashMap::<u32,u32>::new();
   for i in from..to{
    let old=self.current.tags[i];
    let id=*assigned.entry(old).or_insert_with(||{
     let mut spec=f.clone();if spec.scripts.cs_size.is_none(){spec.scripts.cs_size=self.fonts.get(old as usize).and_then(|o|o.scripts.cs_size);}
     tag(&mut self.fonts,spec)
    });
    self.current.tags[i]=id;
   }
  }
 }
 pub fn view(&self)->io::Result<View>{if self.invalid{return Err(io::Error::other("Font assignment became ambiguous; DOCX export stopped to avoid replacing authored fonts. Recover from a saved copy."));}Ok(View{fonts:self.fonts.clone(),tags:self.current.tags.clone()})}
}
thread_local!{static LEDGERS:RefCell<HashMap<usize,Ledger>>=RefCell::new(HashMap::new());}
pub fn clear(h:usize){LEDGERS.with(|m|{m.borrow_mut().remove(&h);});}
pub fn block(h:usize){LEDGERS.with(|m|{m.borrow_mut().insert(h,Ledger{fonts:vec![],current:Snapshot{raw:vec![],tags:vec![]},history:VecDeque::new(),typing:None,invalid:true,font_edited:false});});}
pub fn set(h:usize,doc:&Document,raw:Vec<u16>)->io::Result<()>{match Ledger::new(doc,raw){Ok(l)=>{LEDGERS.with(|m|{m.borrow_mut().insert(h,l);});Ok(())},Err(e)=>{block(h);Err(e)}}}
pub fn format_undo(h:usize){LEDGERS.with(|m|{if let Some(l)=m.borrow_mut().get_mut(&h){if l.font_edited{l.invalid=true;}}});}
pub fn has(h:usize)->bool{LEDGERS.with(|m|m.borrow().contains_key(&h))}
pub fn sync(h:usize,raw:Vec<u16>){LEDGERS.with(|m|{if let Some(v)=m.borrow_mut().get_mut(&h){v.sync(raw);}})}
pub fn assign(h:usize,from:usize,to:usize,f:FontSpec){LEDGERS.with(|m|{if let Some(v)=m.borrow_mut().get_mut(&h){v.apply(from,to,f);}})}
pub fn view(h:usize)->io::Result<Option<View>>{LEDGERS.with(|m|m.borrow().get(&h).map(Ledger::view).transpose())}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn font_face_changes_preserve_independent_complex_sizes() {
        let mut doc=Document::from_text("AB");
        let p=&mut doc.paragraphs[0];
        let mut a=p.runs[0].clone();a.text="A".into();a.style.script_fonts.cs_size=Some(32);
        let mut b=a.clone();b.text="B".into();b.style.script_fonts.cs_size=Some(40);
        p.runs=vec![a,b];
        let mut ledger=Ledger::new(&doc,vec![65,66]).unwrap();
        ledger.apply(0,2,FontSpec::named("Georgia"));
        let view=ledger.view().unwrap();
        let mut actual=Style::default();
        view.style(0,&mut actual);assert_eq!(actual.font,"Georgia");assert_eq!(actual.script_fonts.cs_size,Some(32));
        view.style(1,&mut actual);assert_eq!(actual.font,"Georgia");assert_eq!(actual.script_fonts.cs_size,Some(40));
        ledger.apply(2,2,FontSpec::named("Arial"));ledger.sync(vec![65,66,67]);
        ledger.view().unwrap().style(2,&mut actual);assert_eq!(actual.font,"Arial");assert_eq!(actual.script_fonts.cs_size,Some(40));
    }
}
