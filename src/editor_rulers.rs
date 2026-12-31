use super::*;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Side{Left,Right,Top,Bottom,/// Indents of the paragraph: first line, the others, right edge.
    First,Rest,Tail,/// A tab stop, or a place for a new one.
    Tab(usize),Stop}
#[derive(Clone,Copy)]
pub(super) struct Drag{pub side:Side,pub draft:PageSetup,/// Place of an indent or stop, from the edge of the column.
    pub at:i32}
#[derive(Clone,Copy)]
struct Geometry{x:i32,y:i32,w:i32,h:i32,top:i32,bottom:i32}
fn geometry(s:&State,w:i32,h:i32)->Geometry{
 let top=content_top(s);let bottom=h-STATUS;
 let (pw,ph,y)=if s.preview{let(pw,ph,_)=preview_geometry(s,w,h);let at=crate::flow_layout::scroll_for_page(s.page,ph);let offset=(at+s.preview_scroll).clamp(0,crate::flow_layout::scroll_max(s.pages.len(),ph,(h-top-42).max(40)));(pw,ph,top+4+at-offset)}
 else{let (x,y,pw,ph)=pages::active_sheet(s,w,h);return Geometry{x,y,w:pw,h:ph,top,bottom};};
 Geometry{x:paper_x(s,w,pw),y,w:pw,h:ph,top,bottom}
}
fn many(s:&State)->bool{unsafe{crate::text_control::core(s.edit)}.is_some_and(|c|c.sections.len()>1)}
fn mark(g:Geometry,p:PageSetup,side:Side)->i32{match side{Side::Left=>g.x+g.w*p.left/p.width,Side::Right=>g.x+g.w*(p.width-p.right)/p.width,Side::Top=>g.y+g.h*p.top/p.height,Side::Bottom=>g.y+g.h*(p.height-p.bottom)/p.height,_=>0}}
pub(super) fn hit(s:&State,w:i32,h:i32,x:i32,y:i32)->Option<Side>{
 if !s.ruler||s.gallery{return None;}if s.preview&&many(s){return None;}let p=here(s);let g=geometry(s,w,h);
 if y>=g.top-24&&y<=g.top&&let Some((q,left,wide))=column(s,p){let q=&q;let at=|v:i32|g.x+g.w*(left+v)/p.width;let (l,f)=q.indent();let near=|v:i32,r:i32|x-at(v)<=r&&at(v)-x<=if v==0{-3}else{r};
  if x>mark(g,p,Side::Left)+2||l+f!=0||l!=0{if y<g.top-12&&near(l+f,if l+f==0{9}else{6}){return Some(Side::First);}if let Some(i)=q.tabs.iter().position(|t|(x-at(t.at)).abs()<=4){return Some(Side::Tab(i));}if y>=g.top-12&&near(l,if l==0{9}else{6}){return Some(Side::Rest);}}
  if (at(wide-q.spacing.right)-x)<=6&&x-at(wide-q.spacing.right)<=if q.spacing.right==0{-3}else{6}{return Some(Side::Tail);}
  if x>at(0)+8&&x<at(wide)-6{return Some(Side::Stop);}}
 if y>=g.top-24&&y<=g.top{for side in [Side::Left,Side::Right]{if (x-mark(g,p,side)).abs()<=8{return Some(side);}}}
 if x>=g.x-24&&x<=g.x-2&&y>=g.top&&y<g.bottom{for side in [Side::Top,Side::Bottom]{if (y-mark(g,p,side)).abs()<=8{return Some(side);}}}None
}
/// The paragraph at the cursor, the left edge of its column and the width of it.
fn column(s:&State,p:PageSetup)->Option<(Paragraph,i32,i32)>{if s.preview||s.deck.is_some()||s.apart(){return None;}let c=unsafe{crate::text_control::core(s.edit)}?;let a=c.range().0;if c.s.in_table(a){return None;}let w=pages::frame_width(p);let n=if p.columns>1{c.pages.caret(a).map_or(0,|v|((v.1-p.left as f32)/(w+p.gutter) as f32).floor().clamp(0.0,p.columns as f32-1.0) as i32)}else{0};Some((paras::now(s),p.left+n*(w+p.gutter),w))}
/// Put an indent or stop where it was dropped. A stop pulled off the ruler goes away.
pub(super) fn finish(s:&mut State,d:&Drag,w:i32,h:i32,y:i32)->bool{
 if matches!(d.side,Side::Left|Side::Right|Side::Top|Side::Bottom){return false;}let g=geometry(s,w,h);let off=y>g.top+22||y<g.top-60;let v=d.at;let side=d.side;let Some((q,_,wide))=column(s,here(s)) else{return true};let old=if let Side::Tab(i)=side{q.tabs.get(i).copied()}else{None};
 unsafe{paras::each(s,|p|{let (l,f)=p.indent();match side{Side::First=>{(p.spacing.left,p.spacing.first)=(l,(v-l).max(-l));}Side::Rest=>{let v=v.max((-f).max(0));(p.spacing.left,p.spacing.first)=(v,f);}Side::Tail=>p.spacing.right=(wide-v).max(0),
  _=>{if let Some(o)=old{p.tabs.retain(|t|t.at!=o.at);}if !off&&v>0{p.tabs.retain(|t|(t.at-v).abs()>20);p.tabs.push(crate::docx::Tab{at:v,..old.unwrap_or_default()});p.tabs.sort_by_key(|t|t.at);}}}});}
 s.status=if off&&old.is_some(){"Tab stop removed.".into()}else if matches!(side,Side::Tab(_)|Side::Stop){"Tab stop set. Layout > Tabs changes its kind.".into()}else{"Indent updated.".into()};true
}
/// Snap to an eighth inch, enforce existing document and header/footer constraints.
pub(super) fn adjusted(p:PageSetup,parts:&PageParts,side:Side,value:i32)->PageSetup{
 let mut q=p;let (other,extent,min)=match side{
  Side::Left=>(p.right,p.width,if p.border{360}else{0}),
  Side::Right=>(p.left,p.width,if p.border{360}else{0}),
  Side::Top=>(p.bottom,p.height,if parts.has_header(){720}else if p.border{360}else{0}),
  Side::Bottom=>(p.top,p.height,if parts.has_footer(){720}else if p.border{360}else{0}),
  _=>return p,
 };
 let max=(extent-other-1441).min(5760);if max<min{return p;}
 let v=((value.max(0)+90)/180*180).clamp(min,max);
 match side{Side::Left=>q.left=v,Side::Right=>q.right=v,Side::Top=>q.top=v,Side::Bottom=>q.bottom=v,_=>{}}
 if q.valid(){q}else{p}
}
pub(super) fn update(s:&mut State,w:i32,h:i32,x:i32,y:i32){
 if let Some(d)=s.margin_drag&&!matches!(d.side,Side::Left|Side::Right|Side::Top|Side::Bottom){let p=here(s);let g=geometry(s,w,h);if let Some((_,left,wide))=column(s,p){let v=(((x-g.x)*p.width/g.w.max(1)-left+45).div_euclid(90)*90).clamp(0,wide);s.margin_drag=Some(Drag{at:v,..d});s.status=format!("{:.2} in  ·  {:.2} cm",v as f64/1440.0,v as f64/567.0);}return;}
 if let Some(d)=s.margin_drag{let p=here(s);let g=geometry(s,w,h);let value=match d.side{
  Side::Left=>(x-g.x)*p.width/g.w.max(1),Side::Right=>(g.x+g.w-x)*p.width/g.w.max(1),
  Side::Top=>(y-g.y)*p.height/g.h.max(1),Side::Bottom=>(g.y+g.h-y)*p.height/g.h.max(1),_=>0,
 };let draft=adjusted(p,&s.parts,d.side,value);s.margin_drag=Some(Drag{side:d.side,draft,at:0});let v=match d.side{Side::Left=>draft.left,Side::Right=>draft.right,Side::Top=>draft.top,Side::Bottom=>draft.bottom,_=>0};s.status=format!("{:?} margin: {:.2} in  ·  Release to apply",d.side,v as f64/1440.0);}
}
pub(super) fn draw(c:&Canvas,s:&State,w:i32,h:i32,t:&Theme){
 if !s.ruler||s.gallery{return;}let g=geometry(s,w,h);let p=s.margin_drag.map(|d|d.draft).unwrap_or(if s.preview{paper_of(s,s.page)}else{here(s)});let (y,wide)=(g.top-20,16);
 c.box_fill(0,g.top-24,w,24,t.canvas,0);let shade=blend(t.canvas,t.ink,if s.dark{9}else{7});let clear=if s.dark{0x2c2e33}else{0xffffff};
 let (left,right)=(mark(g,p,Side::Left),mark(g,p,Side::Right));c.box_fill(g.x,y,g.w,wide,shade,0);c.box_fill(left,y,(right-left).max(1),wide,clear,0);
 // Inches count from the margin, as they do for indents.
 for i in -(p.left/180)..=(p.width-p.left)/180{let at=left+g.w*(i*180)/p.width;if at<g.x+2||at>g.x+g.w-2{continue;}if i%8==0{if i!=0{c.text(at-10,y,21,wide,&(i/8).abs().to_string(),10,t.muted,400,DT_CENTER);}}else{let n=if i%4==0{6}else{2};c.box_fill(at,y+(wide-n)/2,1,n,t.muted,0);}}
 if let Some((q,edge,room))=column(s,p){let drag=s.margin_drag;let at=|v:i32|g.x+g.w*(edge+v)/p.width;let (l,f)=q.indent();let live=|side:Side,v:i32|drag.filter(|d|d.side==side).map_or(v,|d|d.at);
  let (a,b)=(at(live(Side::First,l+f)),at(live(Side::Rest,l)));for i in 0..4{c.box_fill(a-4+i,y+i,9-2*i,1,t.accent,0);c.box_fill(b-i,y+wide-7+i,2*i+1,1,t.accent,0);}c.box_fill(b-3,y+wide-3,7,3,t.accent,0);let r=at(live(Side::Tail,room-q.spacing.right));for i in 0..4{c.box_fill(r-i,y+wide-4+i,2*i+1,1,t.accent,0);}
  let mark=|x:i32,k:u8|{let y=y+wide-8;c.box_fill(x,y,2,8,t.ink,0);match k{0=>c.box_fill(x,y+6,6,2,t.ink,0),2=>c.box_fill(x-4,y+6,6,2,t.ink,0),_=>{c.box_fill(x-3,y+6,8,2,t.ink,0);if k==3{c.box_fill(x+4,y+2,2,2,t.ink,0);}}}};
  for (i,s) in q.tabs.iter().enumerate(){mark(at(live(Side::Tab(i),s.at)),s.kind);}if let Some(d)=drag.filter(|d|d.side==Side::Stop){mark(at(d.at),0);}
 }else{for a in [left,right]{c.box_fill(a-3,y+wide-5,7,6,t.accent,1);}}
 let vx=g.x-21;if vx<outline_width(s){return;}let (lo,hi)=(g.top.max(g.y),g.bottom.min(g.y+g.h));if hi<=lo{return;}
 let (tm,b)=(mark(g,p,Side::Top),mark(g,p,Side::Bottom));c.box_fill(vx,lo,wide,hi-lo,shade,0);if b.min(hi)>tm.max(lo){c.box_fill(vx,tm.max(lo),wide,b.min(hi)-tm.max(lo),clear,0);}
 for i in -(p.top/180)..=(p.height-p.top)/180{let at=tm+g.h*(i*180)/p.height;if at<lo+5||at>hi-5{continue;}if i%8==0{if i!=0{c.text(vx-2,at-7,wide+4,14,&(i/8).abs().to_string(),10,t.muted,400,DT_CENTER);}}else{let n=if i%4==0{6}else{2};c.box_fill(vx+(wide-n)/2,at,n,1,t.muted,0);}}
 for a in [tm,b]{if a>=lo&&a<hi{c.box_fill(vx+wide-5,a-3,6,7,t.accent,1);}}
}
