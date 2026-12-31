use super::*;use super::paras::Pa;use super::hf::Hd;
use things::Ob;use grid_ui::Go;use slides::Sl;

// Original geometric line icons, rendered with the same DPI-aware canvas as the
// editor. The hit surface is larger than the drawing; selected tools use tint.
struct IconCanvas<'a>{c:&'a Canvas,x:i32,y:i32,size:i32}
impl IconCanvas<'_>{
 fn q(&self,v:i32)->i32{v*self.size/20}
 fn line(&self,x:i32,y:i32,x2:i32,y2:i32,k:u32,w:i32){self.c.line(self.x+self.q(x),self.y+self.q(y),self.x+self.q(x2),self.y+self.q(y2),k,self.q(w).max(1));}
 fn outline(&self,x:i32,y:i32,w:i32,h:i32,r:i32,k:u32){self.c.outline(self.x+self.q(x),self.y+self.q(y),self.q(w),self.q(h),self.q(r),k)}
 fn circle(&self,x:i32,y:i32,d:i32,k:u32){self.c.circle(self.x+self.q(x),self.y+self.q(y),self.q(d),k)}
 fn box_fill(&self,x:i32,y:i32,w:i32,h:i32,k:u32,r:i32){self.c.box_fill(self.x+self.q(x),self.y+self.q(y),self.q(w),self.q(h),k,self.q(r))}
 fn label(&self,x:i32,y:i32,w:i32,h:i32,t:&str,size:i32,k:u32,bold:bool,center:bool){self.c.label(self.x+self.q(x),self.y+self.q(y),self.q(w),self.q(h),t,self.q(size),k,bold,center)}
}
fn glyph_size(c:&Canvas,x:i32,y:i32,cmd:Cmd,k:u32,size:i32){
 let c=IconCanvas{c,x,y,size};let(x,y)=(0,0);
 let l=|a,b,d,e|c.line(x+a,y+b,x+d,y+e,k,1);
 let ln=|a,b,d,e|c.line(x+a,y+b,x+d,y+e,k,2);
 match cmd{
  Cmd::Cut=>{c.outline(x+1,y+11,7,7,3,k);c.outline(x+12,y+11,7,7,3,k);l(6,12,16,2);l(14,12,4,2);}
  Cmd::Copy=>{c.outline(x+2,y+2,10,13,1,k);c.outline(x+8,y+6,10,13,1,k);}
  Cmd::PasteText=>{c.outline(x+3,y+3,14,16,2,k);c.outline(x+7,y+1,6,4,1,k);for i in 0..3{l(6,9+i*3,14,9+i*3);}}
  Cmd::ZoomMenu=>{c.outline(x+2,y+2,12,12,6,k);ln(13,13,18,18);l(5,8,11,8);l(8,5,8,11);}
  Cmd::FilePage(file_menu::Page::Options)=>{c.outline(x+5,y+5,10,10,5,k);c.outline(x+8,y+8,4,4,2,k);for(a,b,d,e)in [(10,1,10,5),(10,15,10,19),(1,10,5,10),(15,10,19,10)]{l(a,b,d,e);}}
  Cmd::Save=>{c.outline(x+2,y+2,16,16,2,k);c.outline(x+5,y+2,10,5,1,k);c.outline(x+5,y+11,10,7,1,k);}
  Cmd::Undo|Cmd::Redo=>{let flip=cmd==Cmd::Redo;let t=|a|if flip{20-a}else{a};l(t(3),7,t(8),2);l(t(3),7,t(8),12);l(t(3),7,t(13),7);l(t(13),7,t(17),11);l(t(17),11,t(17),16);}
  Cmd::Bold=>{c.label(x,y-1,20,22,"B",18,k,true,true);}
  Cmd::Italic=>{ln(12,3,8,17);l(7,3,16,3);l(4,17,13,17);}
  Cmd::Underline=>{c.label(x,y-2,20,20,"U",16,k,false,true);l(4,18,16,18);}
  Cmd::Strike=>{c.label(x-1,y-1,22,21,"ab",12,k,false,true);ln(1,10,19,10);}
  Cmd::Left|Cmd::Center|Cmd::Right|Cmd::Justify=>{for (i,width) in [16,10,14,8].into_iter().enumerate(){let width=if cmd==Cmd::Justify{16}else{width};let a=if cmd==Cmd::Right{18-width}else if cmd==Cmd::Center{(20-width)/2}else{2};l(a,3+4*i as i32,a+width,3+4*i as i32);}}
  Cmd::List=>{for i in 0..3{c.circle(x+2,y+3+6*i,3,k);l(8,4+6*i,18,4+6*i);}}
  Cmd::Indent=>{for i in 0..3{l(8,4+i*6,18,4+i*6);}l(2,7,6,10);l(6,10,2,13);}
  Cmd::Spacing=>{l(4,2,4,18);l(1,5,4,2);l(4,2,7,5);l(1,15,4,18);l(4,18,7,15);for i in 0..3{l(10,4+i*6,18,4+i*6);}}
  Cmd::Color=>{c.label(x,y-3,20,21,"A",17,k,true,true);c.box_fill(x+2,y+17,16,3,0x357de8,1);}
  Cmd::Position=>{c.label(x,y,20,20,"x",17,k,false,true);},Cmd::ClearFormat=>{c.label(x,y-2,20,18,"A",14,k,false,true);l(3,18,17,18);l(8,14,13,10);},Cmd::Header|Cmd::Footer=>{c.outline(x+4,y+1,12,18,1,k);let yy=if cmd==Cmd::Header{5}else{15};ln(6,yy,14,yy);},Cmd::Effects=>{l(4,13,13,4);l(13,4,17,8);l(17,8,8,17);l(8,17,4,13);l(4,13,3,18);l(3,18,8,17);c.box_fill(x+2,y+19,16,2,0xeab34e,1);}
  Cmd::Track=>{l(2,15,5,18);l(3,14,14,3);l(6,17,17,6);l(14,3,17,6);l(2,19,18,19);}
  Cmd::TrackAccept=>{ln(3,10,8,15);ln(8,15,17,5);}
  Cmd::TrackReject=>{ln(4,4,16,16);ln(16,4,4,16);}
  Cmd::Painter=>{c.outline(x+3,y+2,13,6,1,k);l(16,5,18,5);l(18,5,18,10);l(18,10,10,10);ln(10,10,10,18);}
  Cmd::Flow=>{for i in 0..2{l(4,4+i*4,16,4+i*4);l(4,13+i*4,16,13+i*4);}l(1,3,1,18);}
  Cmd::Head(Hd::First|Hd::Even|Hd::Linked)=>{for i in 0..2{c.outline(x+1+i*10,y+4,8,12,1,k);}match cmd{Cmd::Head(Hd::First)=>c.box_fill(x+3,y+6,4,2,k,0),Cmd::Head(Hd::Even)=>{c.box_fill(x+3,y+6,4,2,k,0);c.box_fill(x+13,y+11,4,2,k,0);}_=>{c.box_fill(x+3,y+6,4,2,k,0);c.box_fill(x+13,y+6,4,2,k,0);}}}
  Cmd::Head(Hd::Number)=>{c.outline(x+3,y+1,14,18,1,k);c.label(x+3,y+4,14,13,"#",11,k,true,true);}
  Cmd::Head(Hd::Other)=>{c.outline(x+3,y+1,14,18,1,k);c.box_fill(x+5,y+3,10,3,k,0);c.box_fill(x+5,y+14,10,3,k,0);}
  Cmd::Head(Hd::Near)=>{l(3,2,17,2);l(10,4,10,12);ln(7,9,10,12);ln(13,9,10,12);l(3,15,17,15);}
  Cmd::Para(Pa::Tabs)=>{l(3,3,3,17);l(3,10,14,10);ln(11,7,14,10);ln(11,13,14,10);l(17,3,17,17);}
  Cmd::Para(Pa::Lines)=>{c.outline(x+2,y+2,16,16,0,k);l(10,2,10,18);l(2,10,18,10);}
  Cmd::Para(Pa::Fill)=>{c.box_fill(x+2,y+3,16,14,blend(0xffffff,k,35),2);for i in 0..3{l(5,6+i*4,15,6+i*4);}}
  Cmd::BlankPage=>{c.outline(x+4,y+1,12,18,1,k);}
  Cmd::Symbol=>{c.label(x,y-2,20,22,"\u{3a9}",16,k,false,true);}
  Cmd::Caption=>{c.outline(x+3,y+1,14,11,1,k);l(3,15,17,15);l(5,18,15,18);}
  Cmd::Columns=>{for i in 0..2{for j in 0..5{l(2+i*9,3+j*3,8+i*9,3+j*3);}}}
  Cmd::TextBox=>{c.outline(x+1,y+3,18,13,1,k);c.label(x,y+2,20,15,"A",11,k,false,true);}
  Cmd::Together=>{c.outline(x+1,y+3,7,13,1,k);c.outline(x+12,y+3,7,13,1,k);l(8,9,12,9);}
  Cmd::SideBySide=>{c.outline(x+1,y+3,8,13,1,k);c.outline(x+11,y+3,8,13,1,k);}
  Cmd::MergeAll=>{c.outline(x+1,y+5,18,12,1,k);l(1,8,19,8);l(7,5,7,8);l(13,5,13,8);}
  Cmd::Compare=>{c.outline(x+2,y+1,11,14,1,k);c.outline(x+8,y+5,11,14,1,k);l(10,10,16,10);l(10,14,16,14);}
  Cmd::Watermark=>{c.outline(x+3,y+2,14,16,1,k);c.label(x+3,y+5,14,12,"W",10,k,true,true);}
  Cmd::Note=>{c.label(x,y-2,20,22,"1*",13,k,true,true);l(2,18,18,18);}
  Cmd::Citation=>{c.label(x,y-2,20,22,"[1]",12,k,true,true);}
  Cmd::Comment=>{c.outline(x+2,y+3,16,12,2,k);l(6,15,4,19);l(4,19,12,15);}
  Cmd::Obj(Ob::Shadow)=>{c.box_fill(x+6,y+6,13,13,k,2);c.box_fill(x+2,y+2,13,13,0xffffff,2);c.outline(x+2,y+2,13,13,2,k);}
  Cmd::Obj(Ob::Wrap)=>{for i in 0..5{let v=3+i*3;if i==0||i==4{l(2,v,18,v);}else{l(2,v,5,v);l(15,v,18,v);}}c.outline(x+7,y+5,7,8,1,k);}
  Cmd::Case=>{c.label(x-1,y-2,22,22,"Aa",13,k,false,true);}
  Cmd::Size=>{c.label(x-2,y-3,16,24,"A",17,k,false,true);c.label(x+10,y+4,12,16,"A",10,k,false,true);}
  Cmd::DateTime=>{c.outline(x+2,y+3,16,15,2,k);l(2,8,18,8);l(6,1,6,5);l(14,1,14,5);c.box_fill(x+11,y+12,4,3,k,0);}
  Cmd::Tick=>{c.outline(x+2,y+2,16,16,2,k);ln(5,10,9,14);ln(9,14,15,6);}
  Cmd::Aloud=>{l(3,8,6,8);ln(6,8,11,3);l(11,3,11,17);ln(11,17,6,12);l(6,12,3,12);l(3,8,3,12);l(14,8,14,12);l(17,6,17,14);}
  Cmd::FullScreen=>{for (a,b,p,q) in [(3,3,1,1),(17,3,-1,1),(3,17,1,-1),(17,17,-1,-1)]{l(a,b,a+5*p,b);l(a,b,a,b+5*q);}}
  Cmd::Grid(Go::Text)=>{c.outline(x+2,y+1,16,8,1,k);l(10,1,10,9);for d in [12,15,18]{l(2,d,18,d);}}
  Cmd::WordCount=>{c.label(x,y-2,20,16,"123",9,k,true,true);l(2,14,18,14);l(2,18,12,18);}
  Cmd::AutoText=>{c.label(x-2,y,16,18,"a",14,k,false,true);ln(11,12,14,16);ln(14,16,19,6);}
  Cmd::SortText|Cmd::Grid(Go::Sort)=>{c.label(x-1,y-3,12,13,"A",10,k,true,true);c.label(x-1,y+8,12,13,"Z",10,k,true,true);ln(15,3,15,17);ln(15,17,12,13);ln(15,17,18,13);}
  Cmd::Grid(Go::Head)=>{c.box_fill(x+2,y+3,16,4,k,0);c.outline(x+2,y+3,16,14,0,k);l(2,11,18,11);}
  Cmd::Form=>{c.outline(x+2,y+5,16,10,2,k);l(5,8,5,12);l(8,12,14,12);}
  Cmd::Grid(Go::Formula)=>{c.label(x,y-2,20,22,"fx",14,k,false,true);}
  Cmd::Grid(Go::Style)=>{c.outline(x+2,y+3,16,14,1,k);c.box_fill(x+2,y+3,16,5,k,1);l(2,12,18,12);l(8,8,8,17);l(13,8,13,17);}
  Cmd::Equation=>{c.label(x,y-2,20,22,"\u{221a}x",13,k,false,true);}
  Cmd::Obj(Ob::Group|Ob::Ungroup)=>{c.outline(x+2,y+2,9,9,1,k);c.outline(x+8,y+8,9,9,1,k);if cmd==Cmd::Obj(Ob::Group){for (a,b) in [(0,0),(16,0),(0,16),(16,16)]{c.box_fill(x+a,y+b,4,4,k,0);}}}
  Cmd::Obj(Ob::LineUp)=>{ln(2,1,2,19);c.outline(x+5,y+3,12,5,1,k);c.outline(x+5,y+12,8,5,1,k);}
  Cmd::Diagram=>{c.outline(x+6,y+2,8,5,1,k);l(10,7,10,10);l(4,10,16,10);for a in [1,12]{l(a+3,10,a+3,13);c.outline(x+a,y+13,7,5,1,k);}}
  Cmd::Grid(g)=>{let plus=|a:i32,b:i32|{l(a-3,b,a+3,b);l(a,b-3,a,b+3);};let cross=|a:i32,b:i32|{l(a-3,b-3,a+3,b+3);l(a-3,b+3,a+3,b-3);};match g{
   Go::RowAbove=>{c.outline(x+2,y+10,16,8,1,k);l(10,10,10,18);plus(10,5);}Go::RowBelow=>{c.outline(x+2,y+2,16,8,1,k);l(10,2,10,10);plus(10,15);}
   Go::ColLeft=>{c.outline(x+10,y+2,8,16,1,k);l(10,10,18,10);plus(5,10);}Go::ColRight=>{c.outline(x+2,y+2,8,16,1,k);l(2,10,10,10);plus(15,10);}
   Go::RowDelete=>{c.outline(x+2,y+2,16,7,1,k);l(10,2,10,9);cross(10,15);}Go::ColDelete=>{c.outline(x+2,y+2,7,16,1,k);l(2,10,9,10);cross(15,10);}
   Go::Merge=>{c.outline(x+2,y+3,16,14,1,k);l(6,10,14,10);l(6,10,8,8);l(6,10,8,12);l(14,10,12,8);l(14,10,12,12);}Go::Split=>{c.outline(x+2,y+3,16,14,1,k);ln(10,3,10,17);}
   Go::Even|Go::Width=>{c.outline(x+2,y+3,16,14,1,k);l(7,3,7,17);l(13,3,13,17);}_=>{c.outline(x+2,y+2,16,16,1,k);l(10,2,10,18);l(2,10,18,10);}}}
  Cmd::Shape|Cmd::Obj(Ob::Change)=>{c.outline(x+2,y+2,11,11,1,k);c.outline(x+8,y+8,10,10,5,k);}
  Cmd::Spell=>{c.label(x,y-2,20,16,"ABC",9,k,true,true);ln(5,13,9,17);ln(9,17,16,10);}
  Cmd::Grammar=>{l(2,4,18,4);l(2,9,15,9);l(2,14,14,14);l(15,16,18,12);}
  Cmd::MailMerge=>{c.outline(x+1,y+5,18,13,2,k);l(1,6,10,12);l(10,12,19,6);}
  Cmd::Picture=>{c.outline(x+2,y+3,16,14,2,k);c.circle(x+5,y+6,3,k);l(3,15,8,10);l(8,10,12,14);l(12,14,15,10);l(15,10,18,13);}
  Cmd::Table=>{c.outline(x+2,y+2,16,16,1,k);for d in [7,13]{l(d,2,d,18);l(2,d,18,d);}}
  Cmd::Link=>{c.outline(x+1,y+7,11,7,3,k);c.outline(x+8,y+5,11,7,3,k);l(7,10,13,10);}
  Cmd::PageParts=>{c.outline(x+4,y+1,12,18,1,k);ln(6,5,14,5);ln(6,15,14,15);}
  Cmd::PageBreak|Cmd::Breaks=>{l(4,1,16,1);l(4,19,16,19);l(4,1,4,7);l(16,1,16,7);l(4,13,4,19);l(16,13,16,19);for a in [1,7,13]{l(a,10,a+4,10);}}
  Cmd::StylePanel=>{c.label(x,y-2,20,22,"Aa",14,k,true,true);l(3,18,17,18);}
  Cmd::Contents|Cmd::Outline=>{c.outline(x+2,y+2,16,16,2,k);for i in 0..3{let a=if i==1{8}else{5};l(a,6+i*4,15,6+i*4);}}
  Cmd::PageSetup=>{c.outline(x+4,y+1,12,18,1,k);c.outline(x+7,y+4,6,12,0,k);}
  Cmd::Find=>{c.outline(x+3,y+2,11,11,6,k);ln(12,12,18,18);}
  Cmd::Preview=>{c.outline(x+4,y+1,12,18,1,k);l(7,6,13,6);l(7,10,13,10);l(7,14,12,14);}
  Cmd::Ruler=>{c.outline(x+1,y+6,18,8,1,k);for a in [4,7,10,13,16]{l(a,6,a,if a%2==0{11}else{9});}}
  Cmd::ZoomOut=>{ln(4,10,16,10);}
  Cmd::ZoomIn=>{ln(4,10,16,10);ln(10,4,10,16);}
  Cmd::Sh(v)=>sheets::sign(v,&|a,b,d,e|l(a,b,d,e),&|a,b,d,e|ln(a,b,d,e),&|a,b,w,h|c.outline(x+a,y+b,w,h,1,k),&|a,b,w,h|c.box_fill(x+a,y+b,w,h,k,0),&|t,n|c.label(x-2,y-2,24,22,t,n,k,true,true)),
  Cmd::Sl(Sl::Turn(n))=>{c.outline(x+1,y+3,18,14,1,k);match n{0=>{l(5,13,15,7);}1=>{for i in 0..4{l(5+i*3,6,5+i*3,14);}}2=>{ln(15,10,6,10);l(6,10,9,7);l(6,10,9,13);}3=>{c.box_fill(x+2,y+4,7,12,k,0);l(12,10,16,10);}4=>{c.box_fill(x+8,y+7,11,10,k,1);}_=>{l(10,3,10,17);l(8,10,4,10);l(12,10,16,10);l(4,10,6,8);l(4,10,6,12);l(16,10,14,8);l(16,10,14,12);}}}
  Cmd::Sl(Sl::Effect(n))=>{match n{0=>{c.outline(x+4,y+4,12,12,1,k);l(4,16,16,4);}1=>{c.box_fill(x+4,y+4,12,12,k,1);}2=>{for i in 0..5{l(4+i*3,4,4+i*3,16);}}3=>{c.outline(x+5,y+2,10,8,1,k);ln(10,19,10,12);l(10,12,7,15);l(10,12,13,15);}_=>{c.box_fill(x+3,y+4,7,12,k,0);c.outline(x+3,y+4,14,12,0,k);}}}
  _=>{c.circle(x+4,y+4,12,k);}
 }
}
/// Symbols from the Windows icon font; the rest are drawn above.
fn code(cmd:Cmd)->Option<u16>{Some(match cmd{Cmd::Head(Hd::Prev)=>0xE70E,Cmd::Head(Hd::Next)=>0xE70D,Cmd::Head(Hd::Clear)=>0xE74D,Cmd::Head(Hd::Close)=>0xE711,
 Cmd::Sh(v)=>return sheets::code(v),Cmd::Pd(v)=>return pdfs::code(v),
 Cmd::Obj(o)=>match o{Ob::Words|Ob::Data=>0xE70F,Ob::Fill|Ob::Colors=>0xE790,Ob::Line=>0xE76D,Ob::Looks|Ob::Style=>0xE771,Ob::Turn=>0xE7AD,Ob::Where=>0xE7C2,Ob::Order=>0xE81E,Ob::Size=>0xE740,Ob::Alt=>0xE946,Ob::Delete=>0xE74D,Ob::Crop=>0xE7A8,Ob::Tune=>0xE706,Ob::Swap=>0xE8B9,Ob::Reset=>0xE777,Ob::Export=>0xE792,Ob::Kind=>0xE9D2,Ob::Legend|Ob::Items=>0xE8FD,Ob::Parts=>0xE8EC,Ob::Flip=>0xE8AB,Ob::Layout=>0xECA5,Ob::TextPlace=>0xE8E3,_=>return None},
 Cmd::Grid(g)=>match g{Go::TableDelete=>0xE74D,Go::Shade=>0xE790,Go::Chart=>0xE9D2,Go::Align=>0xE8E3,_=>return None},
 Cmd::Sl(v)=>match v{Sl::Clip(n)=>[0xE714,0xE768,0xE916,0xE8EE,0xED1A,0xE767,0xE8C6,0xE8AB,0xE740,0xE8B9,0xE74E,0xE8B7][n as usize%12],Sl::New=>0xE710,Sl::Copy=>0xE8C8,Sl::Delete=>0xE74D,Sl::Layout=>0xECA5,Sl::Design(_)=>0xE771,Sl::Back=>0xE790,Sl::Size=>0xE740,Sl::Footer=>0xE8EC,Sl::Notes=>0xE70B,Sl::Show|Sl::ShowHere=>0xE768,Sl::Presenter=>0xE7F4,Sl::TurnAll=>0xE8B3,Sl::Auto=>0xE916,Sl::Hide=>0xED1A,Sl::With=>0xE71B,Sl::Earlier|Sl::Up=>0xE70E,Sl::Later|Sl::Down=>0xE70D,_=>return None},
 Cmd::PasteText=>0xE77F,Cmd::Cut=>0xE8C6,Cmd::Copy=>0xE8C8,Cmd::Bold=>0xE8DD,Cmd::Italic=>0xE8DB,Cmd::Underline=>0xE8DC,Cmd::Strike=>0xEDE0,Cmd::ClearFormat=>0xE75C,
 Cmd::Left=>0xE8E4,Cmd::Center=>0xE8E3,Cmd::Right=>0xE8E2,Cmd::List=>0xE8FD,Cmd::Undo=>0xE7A7,Cmd::Redo=>0xE7A6,Cmd::Save=>0xE74E,Cmd::Find=>0xE721,Cmd::Picture=>0xE8B9,Cmd::Link=>0xE71B,
 Cmd::Comment=>0xE90A,Cmd::BlankPage=>0xE7C3,Cmd::ZoomIn=>0xE710,Cmd::ZoomOut=>0xE738,Cmd::ZoomMenu=>0xE71E,Cmd::Track=>0xE70F,Cmd::TrackAccept=>0xE73E,Cmd::TrackReject=>0xE711,Cmd::Spell=>0xE82D,Cmd::Separate=>0xE78B,Cmd::MailMerge=>0xE715,
 Cmd::Print=>0xE749,Cmd::Pdf=>0xEA90,Cmd::Preview=>0xE736,Cmd::PrevPage=>0xE70E,Cmd::NextPage=>0xE70D,Cmd::Chart=>0xE9D2,Cmd::Envelope=>0xE715,Cmd::Changes=>0xE8FD,Cmd::FilePage(_)=>0xE713,Cmd::Across=>0xE89A,_=>return None})}
fn mark(c:&Canvas,x:i32,y:i32,w:i32,h:i32,cmd:Cmd,size:i32,k:u32){match code(cmd){Some(v)=>c.icon(x,y,w,h,v,size,k),None=>glyph_size(c,x+(w-size-2)/2,y+(h-size-2)/2,cmd,k,size+2)}}
fn has_menu(cmd:Cmd)->bool{matches!(cmd,Cmd::Head(Hd::Number))||matches!(cmd,Cmd::Para(Pa::Lines|Pa::Fill))||matches!(cmd,Cmd::Sh(v) if sheets::has_menu(v))||matches!(cmd,Cmd::Pd(v) if pdfs::has_menu(v))||matches!(cmd,Cmd::Sl(Sl::Layout|Sl::Back|Sl::Size|Sl::Clip(2|5|9))|Cmd::Aloud|Cmd::Grid(Go::Text)|Cmd::Size|Cmd::Case|Cmd::DateTime|Cmd::SortText|Cmd::Grid(Go::Style|Go::Sort)|Cmd::Diagram|Cmd::Equation|Cmd::Obj(Ob::LineUp)|Cmd::TextBox|Cmd::Obj(Ob::TextPlace|Ob::Change|Ob::Fill|Ob::Line|Ob::Looks|Ob::Turn|Ob::Wrap|Ob::Where|Ob::Order|Ob::Crop|Ob::Tune|Ob::Kind|Ob::Colors|Ob::Style|Ob::Legend|Ob::Layout)|Cmd::Grid(Go::Shade|Go::Borders|Go::Align|Go::Merge|Go::Split|Go::Chart)|Cmd::Table|Cmd::Picture|Cmd::Shape|Cmd::Color|Cmd::Effects|Cmd::Position|Cmd::List|Cmd::PageSetup|Cmd::Spacing|Cmd::Indent|Cmd::ZoomMenu|Cmd::Columns|Cmd::Breaks|Cmd::Form|Cmd::Flow|Cmd::Symbol|Cmd::Caption|Cmd::Note|Cmd::Citation|Cmd::Watermark|Cmd::Chart|Cmd::Envelope)}
fn chevron(c:&Canvas,x:i32,y:i32,k:u32){c.icon(x-6,y-6,12,12,0xE70D,7,k);}
/// A small button: icon only, or icon with a caption beside it.
pub(super) fn small(c:&Canvas,s:&mut State,t:&Theme,x:i32,y:i32,w:i32,cmd:Cmd,caption:&str,on:bool){
 if on||s.hover==Some(cmd){c.box_fill(x,y,w,28,if on{t.on}else{t.hover},4);}let k=if on{t.accent}else{t.ink};let menu=has_menu(cmd);
 if caption.is_empty(){mark(c,x,y,if menu{w-10}else{w},28,cmd,15,k);}else{mark(c,x+4,y,20,28,cmd,14,k);c.text(x+29,y,w-31-if menu{12}else{0},28,caption,12,k,400,DT_LEFT);}
 if menu{chevron(c,x+w-8,y+15,t.muted);}s.hits.push((c.rect(x,y,w,28),cmd));
}
/// A tall button with its caption underneath.
pub(super) fn large(c:&Canvas,s:&mut State,t:&Theme,x:i32,w:i32,cmd:Cmd,caption:&str,on:bool){
 if on||s.hover==Some(cmd){c.box_fill(x,Y,w,ROW*2-2,if on{t.on}else{t.hover},4);}let k=if on{t.accent}else{t.ink};
 if let Cmd::Sl(Sl::Design(n))=cmd{let bx=x+(w-56)/2;c.box_fill(bx-1,Y+2,58,33,t.line,0);unsafe{slides::cover(c,n,bx,Y+3,56,31);}}else{mark(c,x,Y+4,w,28,cmd,20,k);}let menu=has_menu(cmd);let cw=c.width(caption,12,400).min(w-if menu{14}else{2});let cx=x+(w-cw-if menu{12}else{0})/2;c.text(cx,Y+33,cw+2,22,caption,12,k,400,DT_LEFT);if menu{chevron(c,cx+cw+8,Y+45,t.muted);}
 s.hits.push((c.rect(x,Y,w,ROW*2-2),cmd));
}
pub(super) fn field(c:&Canvas,s:&mut State,t:&Theme,x:i32,w:i32,text:&str,cmd:Cmd){
 let hot=s.hover==Some(cmd);c.box_fill(x,Y+1,w,26,if hot{t.hover}else{t.ribbon},4);c.outline(x,Y+1,w,26,4,if hot{t.muted}else{t.line});c.text(x+8,Y+1,w-24,26,text,12,t.ink,400,DT_LEFT);chevron(c,x+w-11,Y+15,t.muted);s.hits.push((c.rect(x,Y+1,w,26),cmd));
}
pub(super) fn rule(c:&Canvas,t:&Theme,x:i32){c.box_fill(x,Y+4,1,ROW*2-10,t.line,0);}
pub(super) const Y:i32=79;pub(super) const ROW:i32=30;
pub(super) const BOTTOM:i32=144;
fn active(s:&State,cmd:Cmd,p:&ParaFormat)->bool{match cmd{Cmd::Head(h)=>hf::active(s,h),Cmd::Sl(v)=>slides::active(s,v),Cmd::Sh(v)=>sheets::active(s,v),Cmd::Pd(v)=>pdfs::active(s,v),Cmd::Aloud=>unsafe{voice::reading(GetParent(s.host))},Cmd::FullScreen=>unsafe{frame::is_full(frame::root(s.host))},Cmd::Preview=>s.preview,Cmd::Across=>s.view.across,Cmd::Outline=>s.outline,Cmd::StylePanel=>s.style_panel,Cmd::Ruler=>s.ruler,Cmd::Find=>s.search,Cmd::Link=>s.link_panel,Cmd::PageParts=>s.parts_panel,Cmd::PageBreak=>p.reserved&8!=0,Cmd::Track=>s.track,Cmd::SideBySide=>unsafe{frame::split(GetParent(GetParent(s.host)))},Cmd::Together=>unsafe{frame::together(GetParent(GetParent(s.host)))},_=>false}}
/// The tools of a narrow window are drawn on a longer strip that can be moved sideways.
pub(super) fn draw(c:&Canvas,s:&mut State,w:i32,t:&Theme){
 names(c,s,w,t);let from=s.hits.len();let probe=tools(c,s,w,t,false);if probe<=w{s.shift=0;s.hits.truncate(from);c.box_fill(0,Y-4,w,BOTTOM-Y+3,t.ribbon,0);tools(c,s,w,t,true);return;}
 s.hits.truncate(from);let len=probe+30;s.shift=s.shift.clamp(0,(len-w).max(0));let h=BOTTOM-1;
 unsafe{let mem=CreateCompatibleDC(c.dc);let bmp=CreateCompatibleBitmap(c.dc,c.s(len),c.s(h));let old=SelectObject(mem,bmp);let d=Canvas{dc:mem,dpi:c.dpi};d.box_fill(0,0,len,h,t.ribbon,0);tools(&d,s,w,t,true);BitBlt(c.dc,0,c.s(Y-4),c.s(w),c.s(h)-c.s(Y-4),mem,c.s(s.shift),c.s(Y-4),SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);}
 let (by,right)=(c.s(s.shift),c.s(w));let new:Vec<_>=s.hits.drain(from..).filter_map(|(mut r,k)|{r.left-=by;r.right-=by;r.left=r.left.max(0);r.right=r.right.min(right);(r.right-r.left>c.s(6)).then_some((r,k))}).collect();
 let mut ends=vec![];for (show,x,cmd,code) in [(s.shift>0,0,Cmd::ToolsLeft,0xE76B),(s.shift<len-w,w-24,Cmd::ToolsRight,0xE76C)]{if show{c.box_fill(x,Y-4,24,BOTTOM-Y+3,if s.hover==Some(cmd){t.hover}else{t.ribbon},0);c.box_fill(if x==0{23}else{x},Y,1,ROW*2-2,t.line,0);c.icon(x,Y+16,24,28,code,11,t.ink);ends.push((c.rect(x,Y-4,24,BOTTOM-Y+3),cmd));}}
 s.hits.extend(ends);s.hits.extend(new);
}
fn names(c:&Canvas,s:&mut State,w:i32,t:&Theme){
 let deck=s.deck.is_some();let tabs=if deck{vec![("File",Cmd::File),("Home",Cmd::Tab(0)),("Insert",Cmd::Tab(1)),("Design",Cmd::Tab(10)),("Transitions",Cmd::Tab(11)),("Animations",Cmd::Tab(12)),("Slide show",Cmd::Tab(13)),("Review",Cmd::Tab(4)),("View",Cmd::Tab(3))]}else if s.pdf.is_some(){std::iter::once(("File",Cmd::File)).chain(pdfs::TABS.map(|(n,i)|(n,Cmd::Tab(i)))).collect()}else if s.book.is_some(){vec![("File",Cmd::File),("Home",Cmd::Tab(0)),("Insert",Cmd::Tab(1)),("Page",Cmd::Tab(14)),("Formulas",Cmd::Tab(15)),("Data",Cmd::Tab(16)),("Review",Cmd::Tab(4)),("View",Cmd::Tab(3))]}else{vec![("File",Cmd::File),("Home",Cmd::Tab(0)),("Insert",Cmd::Tab(1)),("Layout",Cmd::Tab(2)),("References",Cmd::Tab(6)),("Review",Cmd::Tab(4)),("Mailings",Cmd::Tab(5)),("View",Cmd::Tab(3))]};let inner=s.inner.as_ref().is_some_and(|i|i.grid.is_none()).then_some(("Header and footer",Cmd::Tab(9)));let own=s.things.pick.as_ref().map(|p|(match &p.object.kind{crate::objects::Kind::Shape(q) if crate::shapes::connector(&q.preset)=>"Line",crate::objects::Kind::Shape(q) if q.preset!="textBox"=>"Shape",_=>p.object.label()},Cmd::Tab(7))).or(s.things.table.then_some(("Table",Cmd::Tab(8)))).or_else(||sheets::table_here(s).map(|_|("Table",Cmd::Tab(17)))).or_else(||sheets::pivot_here(s).map(|_|("Pivot table",Cmd::Tab(18))));
 let list:Vec<_>=tabs.into_iter().chain(inner).chain(own).collect();let plain:i32=list.iter().map(|(n,k)|c.width(n,13,if *k==Cmd::Tab(s.tab){600}else{400})).sum();let quick=plain+list.len() as i32*12+118<=w;let pad=((w-8-if quick{110}else{4}-plain)/list.len() as i32).clamp(6,22);
 let mut x=8;
 for(name,cmd)in list{
  let on=cmd==Cmd::Tab(s.tab);let tw=c.width(name,13,if on{600}else{400});let bw=tw+pad;if s.hover==Some(cmd)&&!on||matches!(cmd,Cmd::Tab(7|8|9|17|18))&&!on{c.box_fill(x+2,44,bw-4,26,t.hover,4);}
  c.text(x,42,bw,30,name,13,if on{t.accent}else{t.ink},if on{600}else{400},DT_CENTER);if on{c.box_fill(x+pad/2,70,tw,2,t.accent,1);}s.hits.push((c.rect(x,42,bw,30),cmd));x+=bw;
 }
 if quick{for (i,cmd) in [Cmd::Undo,Cmd::Redo,Cmd::Save].into_iter().enumerate(){small(c,s,t,w-106+i as i32*33,43,30,cmd,"",false);}}
}
/// The tools of the chosen tab. Returns how much width they need.
fn tools(c:&Canvas,s:&mut State,w:i32,t:&Theme,_show:bool)->i32{
 if s.book.is_some()&&s.tab==0{return sheets::home(c,s,t);}if s.pdf.is_some()&&s.tab==19{return pdfs::home(c,s,t);}
 let words=things::text_edit(s);let target=words.unwrap_or(s.edit);let cf=unsafe{char_fmt(target)};let mut style=from_cf(&cf);let mut cf=cf;let mut side=None;if let Some(p)=s.things.pick.as_ref().filter(|_|words.is_none())&&let Some(o)=p.object.shape(){let l=o.text.looks().remove(0);let t=&o.text;if p.object.floats(){side=Some([1,3,2,4][o.text.align as usize%4]);}style.font=t.font.clone();style.size=t.size;style.color=t.color;cf.mask|=CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE;cf.effects=cf.effects&!(CFM_BOLD|CFM_ITALIC|CFM_UNDERLINE|CFM_STRIKE)|if l.underline{CFM_UNDERLINE}else{0}|if l.strike{CFM_STRIKE}else{0}|if t.bold{CFM_BOLD}else{0}|if t.italic{CFM_ITALIC}else{0};}let mut p=pf();unsafe{send(target,EM_GETPARAFORMAT,0,&mut p as *mut _ as isize);}if let Some(a)=side{p.alignment=a;}if words.is_some()&&p.offset>0{p.numbering=1;}
 // Without a chosen box a slide has no letters to describe.
 let none=s.deck.is_some()&&words.is_none()&&s.things.pick.is_none();if none{p.alignment=0;p.numbering=0;cf.mask=0;}
 if s.tab==0&&s.pdf.is_none(){
  let mut x=10;large(c,s,t,x,52,Cmd::PasteText,"Paste",false);x+=55;
  small(c,s,t,x,Y,30,Cmd::Cut,"",false);small(c,s,t,x+32,Y,30,Cmd::Copy,"",false);let deck=s.deck.is_some();if deck{small(c,s,t,x,Y+ROW,30,Cmd::Sl(Sl::Copy),"",false);small(c,s,t,x+32,Y+ROW,30,Cmd::Sl(Sl::Delete),"",false);}else{small(c,s,t,x,Y+ROW,30,Cmd::Painter,"",s.painter.is_some());small(c,s,t,x+32,Y+ROW,30,Cmd::ClearFormat,"",false);}x+=70;rule(c,t,x);x+=9;
  if deck{large(c,s,t,x,68,Cmd::Sl(Sl::New),"New slide",false);small(c,s,t,x+72,Y,104,Cmd::Sl(Sl::Layout),"Layout",false);small(c,s,t,x+72,Y+ROW,116,Cmd::Sl(Sl::Back),"Background",false);x+=193;rule(c,t,x);x+=9;}
  field(c,s,t,x,128,if none{""}else{&style.font},Cmd::Font);if !deck{small(c,s,t,x+192,Y,34,Cmd::Case,"",false);}field(c,s,t,x+132,56,&if none{String::new()}else{format!("{}",style.size as f32/2.0)},Cmd::Size);
  let mut fx=x;for (cmd,bit,bw) in [(Cmd::Bold,CFM_BOLD,30),(Cmd::Italic,CFM_ITALIC,30),(Cmd::Underline,CFM_UNDERLINE,30),(Cmd::Strike,CFM_STRIKE,30),(Cmd::Position,0,34),(Cmd::Effects,0,34),(Cmd::Color,0,34)]{
   if deck&&matches!(cmd,Cmd::Position|Cmd::Effects){continue;}
   let on=if bit!=0{cf.mask&bit!=0&&cf.effects&bit!=0}else{cmd==Cmd::Position&&style.script!=Script::Normal};small(c,s,t,fx,Y+ROW,bw,cmd,"",on);
   if cmd==Cmd::Color{c.box_fill(fx+5,Y+ROW+21,15,3,style.color,0);}else if cmd==Cmd::Effects{c.box_fill(fx+5,Y+ROW+21,15,3,style.background.unwrap_or(0xffe45c),0);}fx+=bw+if bw==30{1}else{0};}
  x+=if deck{194}else{236};rule(c,t,x);x+=9;
  for(i,(cmd,v))in [(Cmd::Left,1),(Cmd::Center,3),(Cmd::Right,2),(Cmd::Justify,4)].into_iter().enumerate(){small(c,s,t,x+i as i32*37,Y,35,cmd,"",p.alignment==v);}
  for(i,(cmd,on))in [(Cmd::List,p.numbering!=0),(Cmd::Spacing,false),(Cmd::Indent,false),(Cmd::Flow,p.reserved&6!=0),(Cmd::SortText,false)].into_iter().take(if deck{2}else{5}).enumerate(){small(c,s,t,x+i as i32*30-1,Y+ROW,30,cmd,"",on);}
  x+=156;rule(c,t,x);x+=9;
  if deck{large(c,s,t,x,60,Cmd::Shape,"Shape",false);large(c,s,t,x+62,66,Cmd::TextBox,"Text box",false);x+=134;small(c,s,t,x,Y,116,Cmd::Find,"Find, replace",s.search);small(c,s,t,x,Y+ROW,116,Cmd::Sl(Sl::Show),"Slide show",false);return x+118;}
  // Styles show their own look, as many as fit.
  let level=heading_level(p.style);let room=(w-x-150)/84;
  for (name,n) in [("Normal",0usize),("Title",1),("Heading 1",2),("Heading 2",3),("Heading 3",4)].into_iter().take(room.clamp(0,5) as usize){
   let on=match n{0=>level==0&&style.size<=32,1=>level==0&&style.size>32,_=>level as usize==n-1};let cmd=Cmd::StylePick(n);if on||s.hover==Some(cmd){c.box_fill(x,Y,82,ROW*2-2,if on{t.on}else{t.hover},4);}
   let (size,bold,col)=s.presets.get(n).map(|p|((p.size as i32*2/3).clamp(11,20),p.bold,p.color)).unwrap_or((13,n>0,0));let col=if s.dark||col==0{t.ink}else{col};
   c.text(x+3,Y+4,76,30,if n==0{"Body"}else if n==1{"Title"}else{name.trim_start_matches("Heading ")},if n<2{size}else{size},col,if bold{600}else{400},DT_CENTER);c.text(x+2,Y+35,78,18,name,11,if on{t.accent}else{t.muted},400,DT_CENTER);s.hits.push((c.rect(x,Y,82,ROW*2-2),cmd));x+=84;
  }
  x+=2;small(c,s,t,x,Y,116,Cmd::StylePanel,"All styles",s.style_panel);small(c,s,t,x,Y+ROW,116,Cmd::Find,"Find, replace",s.search);x+118
 }else{
  let track=s.track;
  let deck=s.deck.is_some()||s.apart();let ready:Tools=match s.tab{
   _ if deck&&s.tab!=7=>&[(&[(Cmd::Spell,"Spelling")],&[(Cmd::Grammar,"Repeated words")])],
   1=>&[(&[(Cmd::PageBreak,"Page break"),(Cmd::BlankPage,"Blank page")],&[]),(&[(Cmd::Table,"Table")],&[]),(&[(Cmd::Picture,"Picture"),(Cmd::Shape,"Shape"),(Cmd::Chart,"Chart"),(Cmd::Diagram,"Diagram"),(Cmd::TextBox,"Text box")],&[]),(&[(Cmd::Link,"Link"),(Cmd::Equation,"Equation"),(Cmd::Symbol,"Symbol")],&[(Cmd::DateTime,"Date and time"),(Cmd::Tick,"Tick box"),(Cmd::Form,"Form field")]),(&[(Cmd::Header,"Header"),(Cmd::Footer,"Footer")],&[])],
   2=>&[(&[(Cmd::PageSetup,"Page size"),(Cmd::Columns,"Columns"),(Cmd::Breaks,"Breaks")],&[]),(&[(Cmd::Indent,"Indents"),(Cmd::Spacing,"Spacing"),(Cmd::Flow,"Flow")],&[(Cmd::Para(Pa::Tabs),"Tabs"),(Cmd::Para(Pa::Lines),"Borders"),(Cmd::Para(Pa::Fill),"Shading")]),(&[(Cmd::Watermark,"Watermark")],&[])],
   6=>&[(&[(Cmd::Contents,"Contents")],&[]),(&[(Cmd::Note,"Note"),(Cmd::Citation,"Citation"),(Cmd::Caption,"Caption")],&[])],
   4=>&[(&[(Cmd::Spell,"Spelling")],&[(Cmd::Grammar,"Repeated words"),(Cmd::Compare,"Compare versions"),(Cmd::WordCount,"Word count"),(Cmd::AutoText,"Corrections")]),(&[(Cmd::Aloud,"Read aloud")],&[]),(&[(Cmd::Comment,"Comment")],&[]),(&[(Cmd::Track,"Track changes"),(Cmd::Changes,"Changes")],&[(Cmd::TrackAccept,"Accept all"),(Cmd::TrackReject,"Reject all")])],
   5=>&[(&[(Cmd::MailMerge,"Mail merge"),(Cmd::Envelope,"Envelope")],&[])],
   7|8=>own_groups(s),
   9=>&[(&[(Cmd::Head(Hd::Number),"Page number"),(Cmd::DateTime,"Date and time"),(Cmd::Picture,"Picture")],&[]),(&[(Cmd::Head(Hd::Other),"Header / footer")],&[(Cmd::Head(Hd::Prev),"Previous"),(Cmd::Head(Hd::Next),"Next")]),(&[],&[(Cmd::Head(Hd::First),"Different first page"),(Cmd::Head(Hd::Even),"Different odd and even"),(Cmd::Head(Hd::Linked),"Same as section before"),(Cmd::Head(Hd::Near),"Distance from edge")]),(&[(Cmd::Head(Hd::Clear),"Remove"),(Cmd::Head(Hd::Close),"Close")],&[])],
   _=>&[(&[(Cmd::Across,"Two pages"),(Cmd::Preview,"Read")],&[(Cmd::Outline,"Outline"),(Cmd::Ruler,"Rulers"),(Cmd::FullScreen,"Full screen")]),(&[(Cmd::ZoomMenu,"Zoom")],&[]),(&[(Cmd::SideBySide,"Side by side")],&[(Cmd::Together,"Scroll together"),(Cmd::Separate,"Move to new window"),(Cmd::MergeAll,"Bring windows together")]),(&[(Cmd::FilePage(file_menu::Page::Options),"Options")],&[])],
  };
  let groups:Vec<(Vec<(Cmd,&'static str)>,Vec<(Cmd,&'static str)>)>=if s.pdf.is_some(){pdfs::tools(s)}else if s.book.is_some(){sheets::tools(s)}else if deck{slides::tools(s)}else{None}.unwrap_or_else(||{
   let table=s.things.pick.as_ref().is_some_and(|k|slides::is_table(&k.object));let one=|v:&[(Cmd,&'static str)]|v.iter().filter(|(k,_)|!(deck&&*k==Cmd::Obj(Ob::Wrap)||s.book.is_some()&&*k==Cmd::Obj(Ob::Where)||table&&matches!(k,Cmd::Obj(Ob::Layout|Ob::Colors|Ob::Looks|Ob::Shadow|Ob::Ungroup|Ob::Turn)))).map(|(k,n)|(*k,match k{Cmd::Obj(Ob::Items) if table=>"Edit table",Cmd::Track if track=>"Tracking on",Cmd::Aloud if unsafe{voice::reading(GetParent(s.host))}=>"Stop reading",_=>*n})).collect::<Vec<_>>();
   ready.iter().map(|g|(one(g.0),one(g.1))).collect()});
  // Tabs with many tools turn tall buttons into small ones until everything fits.
  let need={let need=|k:usize|{let mut x=10;for (n,(big,stack)) in groups.iter().enumerate(){if n>0{x+=10;}let (b,mut l):(&[(Cmd,&str)],Vec<(Cmd,&str)>)=if n>=k{(&[],big.clone())}else{(big,vec![])};for (cmd,name) in b{x+=(c.width(name,12,400)+if has_menu(*cmd){30}else{16}).max(58)+2;}l.extend(stack.iter());for v in l.chunks(2){x+=v.iter().map(|v|c.width(v.1,12,400)+if has_menu(v.0){14}else{0}).max().unwrap_or(0)+38;}}x};need};let small_from=(0..=groups.len()).rev().find(|k|need(*k)<=w).unwrap_or(0);
  // When even that is too wide, the last columns show their symbols only.
  let mut over=need(small_from)-w;let mut columns:Vec<i32>=vec![];if over>0{for (big,stack) in groups.iter(){let mut l=big.clone();l.extend(stack.iter());columns.extend(l.chunks(2).map(|v|v.iter().map(|v|c.width(v.1,12,400)+if has_menu(v.0){14}else{0}).max().unwrap_or(0)));}}let mut bare=columns.len();while over>0&&bare>0{bare-=1;over-=columns[bare]-12;}let full=columns.is_empty();let mut column=0;
  let mut x=10;
  for (n,(big,stack)) in groups.iter().enumerate(){
   if n>0{rule(c,t,x+4);x+=10;}
   let tall:&[(Cmd,&str)]=if n>=small_from{&[]}else{big};let mut low=if n>=small_from{big.clone()}else{vec![]};low.extend(stack.iter());
   for (cmd,name) in tall{let bw=(c.width(name,12,400)+if has_menu(*cmd){30}else{16}).max(58);large(c,s,t,x,bw,*cmd,name,active(s,*cmd,&p));x+=bw+2;}
   for stack in low.chunks(2){let bw=stack.iter().map(|v|c.width(v.1,12,400)+if has_menu(v.0){14}else{0}).max().unwrap_or(0)+34;let hide=!full&&column>=bare;column+=1;let bw=if hide{44}else{bw};for(i,(cmd,name))in stack.iter().enumerate(){let name=if hide{""}else{name};let on=active(s,*cmd,&p);small(c,s,t,x+2,Y+i as i32*ROW,bw,*cmd,name,on);}x+=bw+4;}
  }
  x
 }
}
type Tools=&'static [(&'static [(Cmd,&'static str)],&'static [(Cmd,&'static str)])];
/// Tools for what is selected.
fn own_groups(s:&State)->Tools{
 use crate::objects::Kind;
 macro_rules! arrange{()=>{(&[],&[(Cmd::Obj(Ob::Wrap),"Wrap"),(Cmd::Obj(Ob::Where),"Position"),(Cmd::Obj(Ob::Order),"Order"),(Cmd::Obj(Ob::Turn),"Rotate"),(Cmd::Obj(Ob::Size),"Size"),(Cmd::Obj(Ob::Alt),"Alt text"),(Cmd::Obj(Ob::Group),"Group"),(Cmd::Obj(Ob::LineUp),"Line up")])}}
 if s.tab==8{return &[(&[(Cmd::Grid(Go::RowAbove),"Row above"),(Cmd::Grid(Go::RowBelow),"Row below"),(Cmd::Grid(Go::ColLeft),"Column left"),(Cmd::Grid(Go::ColRight),"Column right")],&[]),(&[],&[(Cmd::Grid(Go::RowDelete),"Delete row"),(Cmd::Grid(Go::ColDelete),"Delete column"),(Cmd::Grid(Go::TableDelete),"Delete table"),(Cmd::Grid(Go::Chart),"Chart")]),(&[],&[(Cmd::Grid(Go::Merge),"Merge cells"),(Cmd::Grid(Go::Split),"Split cell"),(Cmd::Grid(Go::Even),"Even columns"),(Cmd::Grid(Go::Width),"Widths")]),(&[(Cmd::Grid(Go::Style),"Styles"),(Cmd::Grid(Go::Shade),"Colour"),(Cmd::Grid(Go::Borders),"Borders"),(Cmd::Grid(Go::Align),"Align")],&[(Cmd::Grid(Go::Sort),"Sort"),(Cmd::Grid(Go::Formula),"Formula"),(Cmd::Grid(Go::Text),"To text"),(Cmd::Grid(Go::Head),"Repeat heading")])];}
 if let Some(c)=slides::clips::chosen(s){return if c.video{&[(&[(Cmd::Sl(Sl::Clip(1)),"Play"),(Cmd::Sl(Sl::Clip(2)),"Start"),(Cmd::Sl(Sl::Clip(5)),"Volume"),(Cmd::Sl(Sl::Clip(6)),"Cut")],&[]),(&[],&[(Cmd::Sl(Sl::Clip(3)),"Repeat"),(Cmd::Sl(Sl::Clip(8)),"Whole screen"),(Cmd::Sl(Sl::Clip(4)),"Hide when stopped"),(Cmd::Sl(Sl::Clip(9)),"Cover picture")]),(&[],&[(Cmd::Sl(Sl::Clip(11)),"Replace"),(Cmd::Sl(Sl::Clip(10)),"Save as file"),(Cmd::Obj(Ob::Line),"Border"),(Cmd::Obj(Ob::Shadow),"Shadow")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])]}else{&[(&[(Cmd::Sl(Sl::Clip(1)),"Play"),(Cmd::Sl(Sl::Clip(2)),"Start"),(Cmd::Sl(Sl::Clip(5)),"Volume"),(Cmd::Sl(Sl::Clip(6)),"Cut")],&[]),(&[],&[(Cmd::Sl(Sl::Clip(3)),"Repeat"),(Cmd::Sl(Sl::Clip(7)),"Across slides"),(Cmd::Sl(Sl::Clip(4)),"Hide in the show"),(Cmd::Sl(Sl::Clip(9)),"Cover picture")]),(&[],&[(Cmd::Sl(Sl::Clip(11)),"Replace"),(Cmd::Sl(Sl::Clip(10)),"Save as file")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])]};}
 match s.things.pick.as_ref().map(|p|&p.object.kind){
  Some(Kind::Shape(q)) if crate::shapes::connector(&q.preset)=>&[(&[(Cmd::Obj(Ob::Change),"Change shape"),(Cmd::Obj(Ob::Line),"Line"),(Cmd::Obj(Ob::Looks),"Styles")],&[(Cmd::Obj(Ob::Shadow),"Shadow")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])],
  Some(Kind::Shape(_))=>&[(&[(Cmd::Obj(Ob::Words),"Edit text"),(Cmd::Obj(Ob::Change),"Change shape")],&[]),(&[(Cmd::Obj(Ob::Looks),"Styles"),(Cmd::Obj(Ob::Fill),"Fill"),(Cmd::Obj(Ob::Line),"Outline")],&[(Cmd::Obj(Ob::Shadow),"Shadow"),(Cmd::Obj(Ob::TextPlace),"Place text")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])],
  Some(Kind::Chart(_))=>&[(&[(Cmd::Obj(Ob::Data),"Edit data"),(Cmd::Obj(Ob::Kind),"Chart type")],&[]),(&[(Cmd::Obj(Ob::Style),"Style"),(Cmd::Obj(Ob::Colors),"Colours"),(Cmd::Obj(Ob::Parts),"Titles")],&[(Cmd::Obj(Ob::Legend),"Legend"),(Cmd::Obj(Ob::Flip),"Swap rows and columns")]),(&[],&[(Cmd::Obj(Ob::Wrap),"Wrap"),(Cmd::Obj(Ob::Where),"Position"),(Cmd::Obj(Ob::Order),"Order"),(Cmd::Obj(Ob::Size),"Size"),(Cmd::Obj(Ob::Alt),"Alt text"),(Cmd::Obj(Ob::Delete),"Delete")])],
  Some(Kind::Picture(_))=>&[(&[(Cmd::Obj(Ob::Crop),"Crop"),(Cmd::Obj(Ob::Change),"Crop to shape"),(Cmd::Obj(Ob::Tune),"Corrections"),(Cmd::Obj(Ob::Line),"Border")],&[(Cmd::Obj(Ob::Shadow),"Shadow"),(Cmd::Obj(Ob::Swap),"Replace"),(Cmd::Obj(Ob::Reset),"Reset"),(Cmd::Obj(Ob::Export),"Save as picture")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])],
  Some(Kind::Grid(_))=>&[(&[(Cmd::Obj(Ob::Data),"Edit table"),(Cmd::Obj(Ob::Delete),"Delete")],&[])],
  Some(Kind::Equation(_))=>&[(&[(Cmd::Obj(Ob::Data),"Edit equation"),(Cmd::Size,"Text size"),(Cmd::Color,"Colour")],&[]),(&[(Cmd::Obj(Ob::Export),"Save as picture"),(Cmd::Obj(Ob::Delete),"Delete")],&[])],
  Some(Kind::Group{layout,..}) if !layout.is_empty()=>&[(&[(Cmd::Obj(Ob::Items),"Edit items"),(Cmd::Obj(Ob::Layout),"Layout"),(Cmd::Obj(Ob::Colors),"Colours"),(Cmd::Obj(Ob::Looks),"Styles")],&[(Cmd::Obj(Ob::Shadow),"Shadow"),(Cmd::Obj(Ob::Line),"Outline"),(Cmd::Obj(Ob::Ungroup),"Ungroup")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])],
  _=>&[(&[(Cmd::Obj(Ob::Items),"Edit text"),(Cmd::Obj(Ob::Fill),"Fill"),(Cmd::Obj(Ob::Line),"Outline"),(Cmd::Obj(Ob::Looks),"Styles")],&[(Cmd::Obj(Ob::Shadow),"Shadow"),(Cmd::Obj(Ob::Ungroup),"Ungroup")]),arrange!(),(&[(Cmd::Obj(Ob::Delete),"Delete")],&[])],
 }
}
pub(super) fn status_icon(c:&Canvas,s:&mut State,t:&Theme,x:i32,y:i32,cmd:Cmd,on:bool){if on||s.hover==Some(cmd){c.box_fill(x,y,26,20,if on{t.on}else{t.hover},4);}mark(c,x,y,26,20,cmd,11,if on{t.accent}else{t.ink});s.hits.push((c.rect(x,y,26,20),cmd));}
pub(super) fn hint(cmd:Cmd)->&'static str{
 match cmd{
 Cmd::Pd(v)=>pdfs::hint(v),
 Cmd::ToolsLeft|Cmd::ToolsRight=>"More tools",
 Cmd::Sh(v)=>sheets::hint(v),
 Cmd::Sl(v)=>match v{Sl::Clip(n)=>["Put a video or a sound on this slide","Play it here · double-click","When it starts in the show","Play it again and again","Do not show it while it does not play","How loud it is","Leave out the start or the end","Go on when the next slide comes","Fill the screen while it plays","The picture that is shown before it plays","Save the video or sound as a file","Use another file here"][n as usize%12],Sl::New=>"Add a slide after this one · Ctrl+M",Sl::Copy=>"Duplicate this slide · Ctrl+D",Sl::Delete=>"Delete this slide",Sl::Layout=>"Arrange this slide in another way",Sl::Design(_)=>"Use these colours and fonts for all slides",Sl::Back=>"Colour or picture behind the slide",Sl::Size=>"Wide, standard or your own size",Sl::Footer=>"Slide numbers, date and a line of text on the slides",Sl::Notes=>"What you want to say; not shown to the audience",Sl::Show=>"Start the slide show · F5",Sl::ShowHere=>"Start with this slide · Shift+F5",Sl::Presenter=>"Notes, next slide and time for you; the show on the other screen · Alt+F5",Sl::Turn(_)=>"How this slide comes in",Sl::TurnAll=>"Give every slide the same transition",Sl::Auto=>"Go to the next slide after some seconds",Sl::Hide=>"Leave this slide out of the show",Sl::Effect(_)=>"How the selected object appears",Sl::With=>"Appear without another click",Sl::Earlier=>"Appear before the others",Sl::Later=>"Appear after the others",_=>""},
 Cmd::Obj(o)=>match o{Ob::Words=>"Type text in the shape · double-click",Ob::TextPlace=>"Where the text sits in the shape",Ob::Change=>"Use another shape",Ob::Fill=>"Colour, gradient and transparency",Ob::Line=>"Colour, weight, dashes and arrows",Ob::Shadow=>"Shadow on or off",Ob::Looks=>"Ready-made styles",Ob::Turn=>"Rotate and flip",Ob::Wrap=>"In the text line, in front of or behind the text",Ob::Where=>"Place on the page",Ob::Order=>"Which object covers which",Ob::Size=>"Exact width and height",Ob::Alt=>"Description for people who cannot see it",Ob::Delete=>"Delete",Ob::Crop=>"Hide the edges of the picture",Ob::Tune=>"Brightness, contrast and black and white",Ob::Swap=>"Use another picture here",Ob::Reset=>"Undo all changes to the picture",Ob::Export=>"Save as a PNG file",Ob::Data=>"Change what this shows · double-click",Ob::Group=>"Make one object of the shapes chosen with Shift+click",Ob::Ungroup=>"Take the group apart into single shapes",Ob::LineUp=>"Line up objects chosen with Shift+click, or place one by the margins",Ob::Kind=>"Show the same data as another chart",Ob::Colors=>"Colour set",Ob::Style=>"Overall look of the chart",Ob::Legend=>"Where the legend sits",Ob::Parts=>"Titles, axis range, values and grid lines",Ob::Flip=>"Swap rows and columns of the data",Ob::Items=>"Change the text of the diagram · double-click",Ob::Layout=>"Show the same items as another diagram"},
 Cmd::Form=>"A place to fill in: text, tick box, list or date",Cmd::Grid(g)=>match g{Go::Head=>"Show these rows again at the top of every page",Go::Merge=>"Join selected cells, or this cell with its neighbour",Go::Split=>"Split a cell, or undo a merge",Go::Shade=>"Cell colour",Go::Borders=>"Lines around cells",Go::Align=>"Text at the top, middle or bottom of cells",Go::Even=>"Give all columns the same width",Go::Width=>"Exact column and table width",Go::Style=>"Ready-made table looks",Go::Sort=>"Sort the rows by this column",Go::Formula=>"Add up or calculate cells",Go::Chart=>"Make a chart from this table",Go::Text=>"Turn the table into ordinary text",_=>""},
 Cmd::Aloud=>"Hear the selected text, or everything from the cursor on",Cmd::FullScreen=>"Use the whole screen · F11",Cmd::Case=>"Capital and small letters · Shift+F3",Cmd::DateTime=>"Insert today's date or the time",Cmd::SortText=>"Sort paragraphs or table rows",Cmd::Tick=>"Insert a box to tick; click it to change",Cmd::WordCount=>"Words, characters, paragraphs and pages",Cmd::AutoText=>"Corrections while typing",Cmd::GoTo=>"Go to a page · Ctrl+G",Cmd::FindNext=>"Find the next match · F3",Cmd::ReplaceAll=>"Replace all matches",Cmd::FindCase=>"Match capital and small letters",Cmd::FindWord=>"Find whole words only",
 Cmd::Equation=>"Insert an equation · double-click to change it",
 Cmd::Diagram=>"Insert a process, cycle, hierarchy or other diagram",
 Cmd::Head(h)=>match h{Hd::Number=>"Page number, number of pages, and how pages are counted",Hd::Linked=>"Show the same as in the section before",Hd::First=>"The first page of this section has its own header and footer",Hd::Even=>"Even pages have their own header and footer",Hd::Other=>"Go to the footer or the header of this page",Hd::Prev=>"The header before this one",Hd::Next=>"The next header",Hd::Near=>"Space between the edge of the paper and the text here",Hd::Clear=>"Empty this header or footer",Hd::Close=>"Back to the text · Esc"},
 Cmd::Para(Pa::Tabs)=>"Tab stops of the paragraph; click the ruler to add one",Cmd::Para(Pa::Lines)=>"Lines around the paragraph",Cmd::Para(Pa::Fill)=>"Ground colour of the paragraph",
 Cmd::Home=>"Start screen",Cmd::TabNew=>"New document, presentation, spreadsheet or PDF",Cmd::Separate=>"Give this document its own window",Cmd::MergeAll=>"Put every open document into this window as tabs",Cmd::SideBySide=>"Show two documents next to each other in this window; press again to end",Cmd::Together=>"Scroll both documents at the same time",Cmd::Across=>"Show two pages next to each other",Cmd::Breaks=>"Start a new page or a section with its own page size, margins and columns",Cmd::Columns=>"Lay out text in columns",Cmd::Chart=>"Insert a chart; inside a table it uses the numbers there",Cmd::TextBox=>"Insert a text box, quotation or large heading",Cmd::Envelope=>"Create an envelope or a sheet of labels",Cmd::Changes=>"Review tracked changes one at a time",Cmd::Position=>"Text position",Cmd::ClearFormat=>"Clear formatting",Cmd::Header=>"Edit header",Cmd::Footer=>"Edit footer",Cmd::Cut=>"Cut (Ctrl+X)",Cmd::Copy=>"Copy (Ctrl+C)",Cmd::PasteText=>"Paste (Ctrl+V)",Cmd::Shape=>"Draw a shape, line or arrow",Cmd::Spell=>"Check spelling using Windows",Cmd::Grammar=>"Find repeated words and excessive spaces",Cmd::MailMerge=>"Create one DOCX per CSV record",Cmd::File=>"File menu",Cmd::Save=>"Save · Ctrl+S",Cmd::Undo=>"Undo · Ctrl+Z",Cmd::Redo=>"Redo · Ctrl+Y",
 Cmd::Track=>"Record edits as tracked changes · Ctrl+Shift+E",Cmd::TrackAccept=>"Accept every tracked change",Cmd::TrackReject=>"Reject every tracked change",Cmd::Painter=>"Copy formatting to the next selection",Cmd::Flow=>"Keep paragraphs or lines together",Cmd::BlankPage=>"Insert a blank page",Cmd::Symbol=>"Insert a symbol",Cmd::Caption=>"Add a numbered caption",
 Cmd::Bold=>"Bold · Ctrl+B",Cmd::Italic=>"Italic · Ctrl+I",Cmd::Underline=>"Underline · Ctrl+U",Cmd::Strike=>"Strikethrough",Cmd::Color=>"Text colour",Cmd::Effects=>"Highlight",Cmd::Font=>"Font family",Cmd::Size=>"Font size",Cmd::Left=>"Align left",Cmd::Center=>"Align centre",Cmd::Right=>"Align right",Cmd::Justify=>"Justify text",Cmd::List=>"Bullets and numbering",Cmd::Spacing=>"Paragraph spacing",Cmd::Indent=>"Paragraph indentation",Cmd::StylePanel=>"Open style presets",Cmd::StyleCapture=>"Capture current formatting for a reusable preset",Cmd::StyleReset=>"Reset a style preset",Cmd::StylePick(_)=>"Apply paragraph style",Cmd::Picture=>"Insert a picture",Cmd::Table=>"Insert or edit table",Cmd::Link=>"Insert link · Ctrl+K",Cmd::PageParts=>"Header, footer and page numbering",Cmd::PageBreak=>"Continue on a new page · Ctrl+Enter",Cmd::Contents=>"Insert table of contents",Cmd::PageSetup=>"Paper size, margins and border",Cmd::Preview=>"Switch editing / measured page preview",Cmd::Outline=>"Toggle document outline",Cmd::Ruler=>"Toggle page rulers",Cmd::Find=>"Find / replace · Ctrl+F",Cmd::ZoomOut=>"Zoom out",Cmd::ZoomIn=>"Zoom in",Cmd::ZoomMenu=>"Zoom presets and fit",_=>""}
}

#[cfg(test)]
mod ribbon_tests{
 use super::*;
 fn has_name(c:Cmd)->bool{!hint(c).is_empty()||matches!(c,Cmd::Grid(_))}
 #[test]fn every_tab_has_nonoverlapping_reachable_catalogue_groups(){unsafe{
  let hwnd=create(null_mut(),true,None,false);assert!(!hwnd.is_null());let raw=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut State;let s=&mut *raw;
  let dc=CreateCompatibleDC(null_mut());let screen=GetDC(null_mut());let bmp=CreateCompatibleBitmap(screen,1680,900);ReleaseDC(null_mut(),screen);let old=SelectObject(dc,bmp);
  
  // The tabs of selected things have to fit as well.
  use crate::{objects::*,charts::Chart};let kinds=[Kind::Shape(Shape::named("rect")),Kind::Shape(Shape::named("arrow")),Kind::Chart(Chart::sample("line")),diagram("cycle",&["A".into()],&[0x112233]).kind,Kind::Group{w:10,h:10,parts:vec![],layout:String::new()},Kind::Equation(crate::equation::Equation{text:"x".into(),size:24,color:0}),Kind::Picture(Picture{source:0,crop:[0;4],light:0,contrast:0,gray:false,line:Line::default(),shape:String::new(),shadow:false})];
  for dpi in [96,144]{for w in [MIN_WIDTH,1120,1600]{for (tab,kind) in kinds.iter().map(|k|(7,Some(k))).chain([(8,None)]){s.hits.clear();s.tab=tab;s.things.table=tab==8;s.things.pick=kind.map(|k|things::Pick{cp:0,object:std::sync::Arc::new(Object::new(500,500,k.clone()))});draw(&Canvas{dc,dpi},s,w,&theme(false));
   assert!(s.hits.iter().filter(|h|matches!(h.1,Cmd::Obj(_)|Cmd::Grid(_))).count()>if matches!(kind,Some(Kind::Equation(_))){2}else{8});for (i,(r,cmd)) in s.hits.iter().enumerate(){if !matches!(cmd,Cmd::Undo|Cmd::Redo|Cmd::Save|Cmd::File|Cmd::Tab(_)){assert!(has_name(*cmd),"no hint");}assert!(r.left>=0&&r.right<=w*dpi/96&&r.bottom<=BOTTOM*dpi/96,"{} at width {w} dpi {dpi} out of bounds: {} {} {} {} {}",tab,hint(*cmd),r.left,r.top,r.right,r.bottom);for (q,_) in &s.hits[i+1..]{assert!(r.right<=q.left||q.right<=r.left||r.bottom<=q.top||q.bottom<=r.top,"{kind:?} at width {w}: overlap");}}
  }}}s.things.pick=None;s.things.table=false;
  for dpi in [96,144]{for w in [MIN_WIDTH,1120,1600]{for tab in 0..7{ s.hits.clear();s.tab=tab;let c=Canvas{dc,dpi};draw(&c,s,w,&theme(true));
   let items=&s.hits;for (i,(r,_))in items.iter().enumerate(){assert!(r.left>=0&&r.right<=w*dpi/96&&r.bottom<=BOTTOM*dpi/96,"tab {tab}, width {w}: out of bounds");
    for (q,_)in &items[i+1..]{assert!(r.right<=q.left||q.right<=r.left||r.bottom<=q.top||q.bottom<=r.top,"tab {tab}, width {w}: overlapping hit rects");}
   }
   if tab==1{for cmd in [Cmd::Table,Cmd::Picture,Cmd::Shape,Cmd::Header,Cmd::Footer,Cmd::Link]{assert!(items.iter().any(|(_,c)|*c==cmd));}}
  }}}
  SelectObject(dc,old);DeleteObject(bmp);DeleteDC(dc);s.dirty=false;DestroyWindow(hwnd);
 }}
}
