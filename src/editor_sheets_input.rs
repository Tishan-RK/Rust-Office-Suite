//! Mouse and keyboard on the cells, and typing into them.
use super::*;
#[link(name="user32")]unsafe extern "system"{fn MessageBeep(k:u32)->i32;}

// ---- moving about
fn hidden(s:&Sheet,a:At)->bool{s.row_px(a.0)==0.0||s.col_px(a.1)==0.0}
/// The next cell that can be seen, past joined cells.
fn next(s:&Sheet,a:At,dr:i64,dc:i64)->At{
    let m=s.merged(a).unwrap_or(Rect::one(a));let (mut r,mut c)=(if dr>0{m.r1}else if dr<0{m.r0}else{a.0} as i64,if dc>0{m.c1}else if dc<0{m.c0}else{a.1} as i64);
    loop{r+=dr;c+=dc;if r<0||c<0||r>=ROWS as i64||c>=COLS as i64{return a;}let q=(r as u32,c as u32);if !hidden(s,q){return s.merged(q).map_or(q,|m|m.start());}}
}
/// Ctrl and an arrow: to the end of the filled cells, or to the next filled one.
fn jump(s:&Sheet,a:At,dr:i64,dc:i64)->At{
    let full=|q:At|!s.value(q).is_empty();let go=|q:At|{let (r,c)=(q.0 as i64+dr,q.1 as i64+dc);(r>=0&&c>=0&&r<ROWS as i64&&c<COLS as i64).then_some((r as u32,c as u32))};let Some(n)=go(a) else{return a};
    if full(a)&&full(n){let mut q=n;while let Some(n)=go(q){if !full(n){break;}q=n;}return q;}
    let hit=if dc!=0{let row=s.rows.get(&a.0);if dc>0{row.and_then(|w|w.cells.iter().find(|c|c.0>a.1&&!c.1.v.is_empty()).map(|c|c.0))}else{row.and_then(|w|w.cells.iter().rev().find(|c|c.0<a.1&&!c.1.v.is_empty()).map(|c|c.0))}.map(|c|(a.0,c))}
        else{let f=|(r,w):(&u32,&Arc<crate::book::Row>)|w.get(a.1).filter(|c|!c.v.is_empty()).map(|_|(*r,a.1));if dr>0{s.rows.range(a.0+1..).find_map(f)}else{s.rows.range(..a.0).rev().find_map(f)}};
    let mut q=hit.unwrap_or(match (dr,dc){(1,_)=>(ROWS-1,a.1),(-1,_)=>(0,a.1),(_,1)=>(a.0,COLS-1),_=>(a.0,0)});while hidden(s,q){match if dr+dc>0{go(q)}else{let (r,c)=(q.0 as i64+dr,q.1 as i64+dc);(r>=0&&c>=0).then_some((r as u32,c as u32))}{Some(n)=>q=n,None=>break}}q
}
/// Choose a cell. `extend` keeps the other corner, `more` keeps what was chosen before.
pub(super) unsafe fn select(hwnd:HWND,s:&mut State,a:At,extend:bool,more:bool){unsafe{
    if s.things.pick.is_some(){unpick(s);}let d=desk(s);let sheet=d.b.now().clone();let p=d.spot_mut();if extend{let r=grown(&sheet,Rect::of(p.cur,a));*p.picked.last_mut().unwrap()=r;p.from=a;}else{let a=sheet.merged(a).map_or(a,|m|m.start());p.cur=a;p.from=a;let r=sheet.merged(a).unwrap_or(Rect::one(a));if more{p.picked.push(r);}else{p.picked=vec![r];}}
    d.over=None;if d.drag.is_none(){reveal(d,a);}moved_on(hwnd,s);
}}
pub(super) unsafe fn moved_on(hwnd:HWND,s:&mut State){unsafe{desk(s).total=None;if !s.status.is_empty()&&!s.status.ends_with("saved."){s.status.clear();}bar(s);if table_here(s).is_none()&&s.tab==17||pivots::here(s).is_none()&&s.tab==18{s.tab=0;}{let d=desk(s);let w=pivots::room(d);if w!=d.aside{d.aside=w;place(s);}}repaint(hwnd,s);}}
pub(super) unsafe fn choose_area(hwnd:HWND,s:&mut State,r:Rect){unsafe{if s.things.pick.is_some(){unpick(s);}let d=desk(s);let sheet=d.b.now().clone();let r=grown(&sheet,r);let p=d.spot_mut();p.picked=vec![r];p.cur=r.start();p.from=(r.r1,r.c1);let a=r.start();reveal(d,a);moved_on(hwnd,s);}}
/// Show another sheet.
pub(super) unsafe fn show_sheet(hwnd:HWND,s:&mut State,id:u32){unsafe{let d=desk(s);let Some(i)=d.b.sheets.iter().position(|s|s.id==id) else{return};if s.things.pick.is_some(){unpick(s);}let d=desk(s);d.b.active=i;d.over=None;let shown:Vec<u32>=d.b.sheets.iter().filter(|s|s.state==0).map(|s|s.id).collect();if let Some(n)=shown.iter().position(|x|*x==id){if n<d.first_tab{d.first_tab=n;}else if !d.tabs.is_empty()&&!d.tabs.iter().any(|t|t.1==id)&&n>d.first_tab&&d.tabs.last().is_some_and(|t|t.0.right+228*d.size.2/96>d.size.0*55/100){d.first_tab=(n+1).saturating_sub(d.tabs.len());}}settle_view(hwnd,s);}}
pub(super) unsafe fn turn_sheet(hwnd:HWND,s:&mut State,by:i32){unsafe{let d=desk(s);let shown:Vec<u32>=d.b.sheets.iter().filter(|s|s.state==0).map(|s|s.id).collect();let i=shown.iter().position(|x|*x==d.id()).unwrap_or(0) as i32+by;if let Some(id)=usize::try_from(i).ok().and_then(|i|shown.get(i)).copied(){show_sheet(hwnd,s,id);}}}
pub(super) fn scroll(d:&mut Desk,rows:i64,cols:i64){let s=d.b.now().clone();let f=frame_of(d);let e=extent(&s,&d.spot(),&f);let p=d.spot_mut();let go=|from:u32,by:i64,low:u32,high:u32,gone:&dyn Fn(u32)->bool|{let mut v=from;let mut n=by.abs();while n>0{if by>0{if v>=high{break;}v+=1;}else{if v<=low{break;}v-=1;}if !gone(v){n-=1;}}v};p.top.0=go(p.top.0,rows,s.hold.0,e.0.max(p.top.0+1).min(ROWS-1),&|r|s.row_px(r)==0.0);p.top.1=go(p.top.1,cols,s.hold.1,e.1.max(p.top.1+1).min(COLS-1),&|c|s.col_px(c)==0.0);}
/// After an entry: down, or on to the next cell of what is chosen.
unsafe fn advance(hwnd:HWND,s:&mut State,dr:i64,dc:i64){unsafe{
    let d=desk(s);let sheet=d.b.now().clone();let mut p=d.spot();let joined=sheet.merged(p.cur);let many=p.picked.len()>1||!p.picked[0].single()&&joined!=Some(p.picked[0]);
    if many{let mut i=p.picked.iter().position(|r|r.has(p.cur)).unwrap_or(0);let mut a=p.cur;for _ in 0..100_000{let r=p.picked[i];let (mut y,mut x)=(a.0 as i64+dr,a.1 as i64+dc);if dr!=0{if y>r.r1 as i64{y=r.r0 as i64;x+=1;}else if y<r.r0 as i64{y=r.r1 as i64;x-=1;}}else if x>r.c1 as i64{x=r.c0 as i64;y+=1;}else if x<r.c0 as i64{x=r.c1 as i64;y-=1;}
            if y>r.r1 as i64||x>r.c1 as i64{i=(i+1)%p.picked.len();a=p.picked[i].start();}else if y<r.r0 as i64||x<r.c0 as i64{i=(i+p.picked.len()-1)%p.picked.len();a=(p.picked[i].r1,p.picked[i].c1);}else{a=(y as u32,x as u32);}if !hidden(&sheet,a)&&sheet.merged(a).is_none_or(|m|m.start()==a){break;}}
        p.cur=a;d.spot_mut().cur=a;reveal(d,a);moved_on(hwnd,s);return;}
    if dc>0&&d.turn==0{d.turn=p.cur.1 as i32+1;}let mut a=next(&sheet,p.cur,dr,dc);if dr!=0&&d.turn>0{a.1=d.turn as u32-1;d.turn=0;}let turn=d.turn;select(hwnd,s,a,false,false);desk(s).turn=turn;
}}

// ---- typing
pub(super) unsafe fn caret(e:HWND)->usize{unsafe{let (mut a,mut b)=(0u32,0u32);send(e,0xb0,&mut a as *mut _ as usize,&mut b as *mut _ as isize);let t={let n=GetWindowTextLengthW(e).max(0) as usize;let mut v=vec![0u16;n+1];GetWindowTextW(e,v.as_mut_ptr(),n as i32+1);v};b as usize-t[..(b as usize).min(t.len())].iter().filter(|u|**u==13).count()}}
/// Position in the control for a position in the text, which has one unit for each line end.
fn place_in(t:&str,at:usize)->usize{let mut o=0;let mut n=0;for c in t.chars(){if n>=at{break;}n+=c.len_utf16();o+=if c=='\n'{2}else{c.len_utf16()};}o}
fn part(t:&str,a:usize,b:usize)->String{String::from_utf16_lossy(&t.encode_utf16().skip(a).take(b.saturating_sub(a)).collect::<Vec<_>>())}
pub(super) unsafe fn begin(hwnd:HWND,s:&mut State,first:Option<&str>,quick:bool){unsafe{
    let d=desk(s);if d.typing.is_some(){return;}let sheet=d.b.now().clone();let at=d.at();if !sheet.is_cells()||d.preview.is_some(){return;}if let Err(e)=d.b.free(sheet.id,&[Rect::one(at)]).and_then(|_|d.b.pivot_free(sheet.id,&[Rect::one(at)])){s.status=e;repaint(hwnd,s);return;}
    let st=d.b.style(sheet.style_at(at)).clone();let start=d.b.input_text(sheet.id,at);let k=d.size.2 as f32/96.0*d.zoom() as f32/100.0;let name=wide(&st.font.name);let font=CreateFontW(-((st.font.size as f32/20.0*4.0/3.0*k).round().max(6.0) as i32),0,0,0,if st.font.bold{700}else{400},st.font.italic as u32,0,0,1,0,0,5,0,name.as_ptr());
    let percent=first.is_some_and(|t|t.chars().all(|c|c.is_ascii_digit()))&&number::code(&st.num).percent();let text=first.map_or(start.clone(),|t|if percent{format!("{t}%")}else{t.to_owned()});d.typing=Some(Typing{sheet:sheet.id,at,start,quick,point:None,list:vec![],choice:0,font});d.quiet=true;send(d.cell,WM_SETFONT,font as usize,0);write(d.cell,&text);write(d.field,&text);d.quiet=false;send(d.cell,0xb9,0,0);send(d.cell,0xcd,0,0);
    let n=first.map_or(text.encode_utf16().count(),|t|t.encode_utf16().count());let n=place_in(&text,n);reveal(d,at);let e=d.cell;let own=GetFocus()==d.field;place(s);if !own{SetFocus(e);send(e,0xb1,n,n as isize);}after_text(hwnd,s);repaint(hwnd,s);
}}
unsafe fn end(hwnd:HWND,s:&mut State){unsafe{let d=desk(s);if let Some(t)=d.typing.take(){d.quiet=true;write(d.cell,"");d.quiet=false;send(d.cell,WM_SETFONT,0,0);DeleteObject(t.font);if t.sheet!=d.id()&&let Some(i)=d.b.sheets.iter().position(|s|s.id==t.sheet){d.b.active=i;}}let had=GetFocus();if had==d.cell||had==d.field{SetFocus(d.grid);}settle_view(hwnd,s);}}
/// Brackets that were opened and not closed.
fn missing(t:&str)->usize{let mut q=None;let mut n=0i32;for c in t.chars(){match q{Some(x)=>if c==x{q=None;},None=>match c{'"'|'\''=>q=Some(c),'('=>n+=1,')'=>n-=1,_=>{}}}}n.max(0) as usize}
/// Take over what was typed. False when it cannot be used and stays open.
pub(super) unsafe fn commit(hwnd:HWND,p:*mut State,all:bool,array:bool)->bool{unsafe{
    let s=&mut *p;if s.book.is_none(){return true;}let d=desk(s);let Some(t)=&d.typing else{return true};let mut text=read(d.cell);let (id,at)=(t.sheet,t.at);if text==t.start&&!all&&!array{end(hwnd,s);return true;}
    if let Some(f)=text.strip_prefix('=')&&calc::parse(f,&d.b).is_err(){let more=text.clone()+&")".repeat(missing(&text));if calc::parse(&more[1..],&d.b).is_ok(){text=more;}}
    let areas=if all||array{d.spots.get(&id).map_or(vec![Rect::one(at)],|p|p.picked.clone())}else{vec![Rect::one(at)]};let own=areas[areas.len()-1];
    let done=d.b.act("Typing",|b|{b.free(id,&areas)?;if array{return b.enter_array(id,own,&text);}
        let mut n=0;for r in &areas{let r=if areas.len()==1&&r.single(){*r}else{b.inner(id,*r)};for a in r.cells(){if b.sheet(id).and_then(|s|s.merged(a)).is_some_and(|m|m.start()!=a){continue;}let t=if all&&text.starts_with('=')&&a!=at{match calc::parse(&text[1..],b){Ok(n)=>format!("={}",calc::text(&calc::copied(&n,a.0 as i64-at.0 as i64,a.1 as i64-at.1 as i64),b,false)),Err(_)=>text.clone()}}else{text.clone()};b.enter(id,a,&t)?;b.grow_tables(id,a);n+=1;if n>200_000{return Err("That are too many cells for one entry.".into());}}}b.table_heads(id);Ok(())});
    if let Err(e)=done{MessageBeep(0x30);s.status=e.clone();MessageBoxW(hwnd,wide(&format!("{e}\n\nTo type it as plain text, put an apostrophe (') in front.")).as_ptr(),wide("This entry cannot be used").as_ptr(),MB_ICONWARNING);if IsWindow(hwnd)==0{return false;}let d=desk(&mut *p);SetFocus(d.cell);return false;}
    if let Some((how,title,why))=d.b.refuse(id,at){let title=if title.is_empty(){"Input check"}else{&title};let r=match how{0=>MessageBoxW(hwnd,wide(&why).as_ptr(),wide(title).as_ptr(),MB_RETRYCANCEL|MB_ICONERROR),1=>MessageBoxW(hwnd,wide(&format!("{why}\n\nKeep it anyway?")).as_ptr(),wide(title).as_ptr(),MB_YESNOCANCEL|MB_ICONWARNING),_=>MessageBoxW(hwnd,wide(&why).as_ptr(),wide(title).as_ptr(),MB_OKCANCEL|MB_ICONINFORMATION)};
        if !matches!(r,IDYES|IDOK){let d=desk(&mut *p);d.b.back(false);d.b.redo.pop();if matches!(r,IDRETRY|IDNO){settle_view(hwnd,&mut *p);let d=desk(&mut *p);SetFocus(d.cell);send(d.cell,0xb1,0,-1);return false;}end(hwnd,&mut *p);return true;}}
    let d=desk(&mut *p);let rows:Vec<u32>=areas.iter().flat_map(|r|r.r0..=r.r1.min(r.r0+500)).collect();view::fit_rows(&mut d.b,id,&rows);
    if let Some(s)=d.b.sheet(id)&&matches!(s.value(at),Value::Num(_))&&s.column(at.1).and_then(|k|k.width).is_none()&&s.merged(at).is_none()&&!number::code(&d.b.style(s.style_at(at)).num).is_general()&&let Some(w)=view::best_width(&d.b,s,at.1,Some((at.0,at.0)))&&w>s.col_px(at.1){d.b.sheet_mut(id).unwrap().change_column(at.1,at.1,&|k|k.width=Some(px_width(w)));}
    let around=d.b.loops.first().copied();end(hwnd,&mut *p);let s=&mut *p;changed(hwnd,s);if let Some((i,a))=around{let n=desk(s).b.sheet(i).map_or(String::new(),|s|s.name.clone());s.status=format!("A formula depends on its own result: {n}!{}",cell_name(a));}true
}}
/// Finish typing before something else happens.
pub(in crate::ui::editor) unsafe fn settle(hwnd:HWND,p:*mut State)->bool{unsafe{commit(hwnd,p,false,false)}}
/// Follow the text: functions that fit, the size of the box, the other box.
unsafe fn after_text(hwnd:HWND,s:&mut State){unsafe{
    let d=desk(s);let e=if GetFocus()==d.field{d.field}else{d.cell};let t=read(e);let at=caret(e);let mut list=vec![];
    if t.starts_with('=')&&d.typing.as_ref().is_some_and(|q|q.point.is_none())&&let Some((_,w))=word(&t,at)&&w.chars().next().is_some_and(|c|c.is_alphabetic()){let u=w.to_uppercase();let mut v:Vec<_>=calc_fn::all().iter().filter(|f|f.name.starts_with(&u)).collect();v.sort_by_key(|f|(f.name.len()>u.len()+4,f.name));list.extend(v.into_iter().take(40).map(|f|(f.name.to_owned(),f.args.to_owned(),f.help.to_owned())));list.extend(d.b.names.iter().filter(|n|!n.hidden&&n.name.to_uppercase().starts_with(&u)).map(|n|(n.name.clone(),calc::text(&n.node,&d.b,false),"A name in this workbook.".into())));list.extend(d.b.sheets.iter().flat_map(|s|&s.tables).filter(|t|t.name.to_uppercase().starts_with(&u)).map(|t|(t.name.clone(),t.rect.name(),"A table in this workbook.".into())));if read_cell(&w).is_some()&&!list.iter().any(|l|l.0==u){list.clear();}}
    if let Some(q)=&mut d.typing{if q.list!=list{q.choice=0;}q.list=list;}place(s);InvalidateRect(desk(s).grid,null(),0);let _=hwnd;
}}
/// The name that ends at the cursor, outside of quotation marks.
pub(super) fn word(t:&str,at:usize)->Option<(usize,String)>{let head=part(t,0,at);if head.matches('"').count()%2==1||head.matches('\'').count()%2==1{return None;}let c:Vec<char>=head.chars().collect();let mut i=c.len();while i>0&&(c[i-1].is_alphanumeric()||matches!(c[i-1],'_'|'.')){i-=1;}if i==c.len()||i>0&&matches!(c[i-1],'!'|'['|'$'|':'){return None;}let w:String=c[i..].iter().collect();Some((at-w.encode_utf16().count(),w))}
/// The function around the cursor with its arguments.
pub(super) fn signature(t:&str,at:usize)->Option<String>{if !t.starts_with('='){return None;}let c:Vec<char>=part(t,0,at).chars().collect();let mut open:Vec<(String,usize)>=vec![];let mut q=None;let mut name=String::new();for x in &c{if let Some(e)=q{if *x==e{q=None;}continue;}match x{'"'|'\''=>{q=Some(*x);name.clear();}'('=>open.push((std::mem::take(&mut name),0)),')'=>{open.pop();name.clear();}','=>{if let Some(o)=open.last_mut(){o.1+=1;}name.clear();}x if x.is_alphanumeric()||matches!(x,'_'|'.')=>name.push(*x),_=>name.clear()}}
    let (n,i)=open.into_iter().rev().find(|o|!o.0.is_empty())?;let f=calc_fn::find(&n.to_uppercase())?;let args:Vec<&str>=f.args.split(", ").collect();let at=i.min(args.len().saturating_sub(1));Some(format!("{}({})",f.name,args.iter().enumerate().map(|(k,a)|if k==at{format!("\u{25b8}{a}")}else{(*a).to_owned()}).collect::<Vec<_>>().join(", ")))}
/// The ranges in a formula: from and to in UTF-16 units, sheet and cells.
pub(super) fn refs(t:&str,b:&Book)->Vec<(usize,usize,Option<u32>,Rect)>{
    let mut o=vec![];if !t.starts_with('='){return o;}let c:Vec<char>=t.chars().collect();let mut i=1;let units=|n:usize|c[..n].iter().map(|c|c.len_utf16()).sum::<usize>();
    while i<c.len(){if c[i]=='"'{i+=1;while i<c.len()&&c[i]!='"'{i+=1;}i+=1;continue;}let from=i;let mut sheet=None;if c[i]=='\''{let mut n=String::new();i+=1;while i<c.len(){if c[i]=='\''{if c.get(i+1)==Some(&'\''){i+=1;}else{break;}}n.push(c[i]);i+=1;}i+=1;if c.get(i)!=Some(&'!'){continue;}i+=1;sheet=Some(n);}
        let s=i;while i<c.len()&&(c[i].is_alphanumeric()||matches!(c[i],'_'|'.'|'$'|':'|'!')){if c[i]=='!'&&sheet.is_none(){sheet=Some(c[s..i].iter().collect());}i+=1;}if i==s{i+=1;continue;}
        let w:String=c[s..i].iter().collect();let w=w.rsplit('!').next().unwrap_or("").to_owned();if c.get(i)==Some(&'('){continue;}let id=match &sheet{Some(n)=>match calc::Names::sheet_id(b,n){Some(i)=>Some(i),None=>continue},None=>None};if let Some(r)=Rect::read(&w).filter(|_|w.contains(|c:char|c.is_ascii_digit())||w.contains(':')){o.push((units(from),units(i),id,r));}}
    o
}
/// Whether a click on a cell belongs into the formula that is being typed.
unsafe fn can_point(d:&Desk)->bool{unsafe{let Some(q)=&d.typing else{return false};let e=if GetFocus()==d.field{d.field}else{d.cell};let t=read(e);if !t.starts_with('='){return false;}if q.point.is_some(){return true;}let head=part(&t,0,caret(e));if head.matches('"').count()%2==1{return false;}matches!(head.trim_end().chars().last(),Some('='|'+'|'-'|'*'|'/'|'^'|'&'|'<'|'>'|'('|','|':'|';'|'{'|'@'))}}
/// Put the range between two cells into the formula, in place of the one pointed at before.
unsafe fn point(hwnd:HWND,s:&mut State,a:At,b:At,rect:Option<Rect>){unsafe{
    let d=desk(s);let e=if GetFocus()==d.field{d.field}else{d.cell};let t=read(e);let here=d.id();let sheet=d.b.now().clone();let r=rect.unwrap_or_else(||grown(&sheet,Rect::of(a,b)));let r=if rect.is_none()&&a==b&&sheet.merged(a)==Some(r){Rect::one(r.start())}else{r};
    let name=if sheet.id!=d.typing.as_ref().map_or(0,|q|q.sheet){format!("{}!{}",calc::quoted(&sheet.name),r.name())}else{r.name()};let q=d.typing.as_mut().unwrap();let (from,to)=q.point.map_or_else(||{let c=caret(e);(c,c)},|p|(p.0,p.1));let new=part(&t,0,from)+&name+&part(&t,to,usize::MAX/2);let end=from+name.encode_utf16().count();q.point=Some((from,end,a,b));q.list.clear();
    d.quiet=true;write(d.cell,&new);write(d.field,&new);d.quiet=false;let c=place_in(&new,end);send(e,0xb1,c,c as isize);let _=here;place(s);repaint(hwnd,s);
}}
/// Put a function or name in place of the letters before the cursor.
pub(super) unsafe fn accept(hwnd:HWND,s:&mut State,i:usize){unsafe{
    let d=desk(s);let e=if GetFocus()==d.field{d.field}else{d.cell};let t=read(e);let at=caret(e);let Some((name,_,help))=d.typing.as_ref().and_then(|q|q.list.get(i)).cloned() else{return};let Some((from,_))=word(&t,at) else{return};let call=!help.starts_with("A name in")&&!help.starts_with("A table in")&&!part(&t,at,at+1).starts_with('(');let put=if call{format!("{name}(")}else{name};
    let new=part(&t,0,from)+&put+&part(&t,at,usize::MAX/2);let c=place_in(&new,from+put.encode_utf16().count());d.quiet=true;write(d.cell,&new);write(d.field,&new);d.quiet=false;send(e,0xb1,c,c as isize);after_text(hwnd,s);
}}
pub(super) unsafe extern "system" fn edit_proc(e:HWND,msg:u32,wp:WPARAM,lp:LPARAM,which:usize,parent:usize)->LRESULT{unsafe{
    let hwnd=parent as HWND;let p=tabs::state(hwnd);if p.is_null()||(*p).book.is_none(){return DefSubclassProc(e,msg,wp,lp);}let (ctrl,shift,alt)=(GetKeyState(VK_CONTROL as i32)<0,GetKeyState(VK_SHIFT as i32)<0,GetKeyState(VK_MENU as i32)<0);let k=wp as u16;
    if which==3{match msg{WM_KEYDOWN if k==VK_RETURN=>{let t=read(e);SetFocus(desk(&mut *p).grid);tools::go_to(hwnd,p,&t);return 0;},WM_KEYDOWN if k==VK_ESCAPE=>{SetFocus(desk(&mut *p).grid);bar(&mut *p);return 0;},WM_CHAR if matches!(wp,13|27)=>return 0,_=>return DefSubclassProc(e,msg,wp,lp)}}
    match msg{
        WM_KEYDOWN|WM_SYSKEYDOWN=>{
            let s=&mut *p;let d=desk(s);let listing=d.typing.as_ref().is_some_and(|q|!q.list.is_empty());if d.typing.is_none(){if k==VK_ESCAPE{SetFocus(d.grid);return 0;}return DefSubclassProc(e,msg,wp,lp);}
            if listing&&!ctrl&&!alt{let q=d.typing.as_mut().unwrap();let n=q.list.len();match k{VK_DOWN=>{q.choice=(q.choice+1)%n;InvalidateRect(d.grid,null(),0);return 0;}VK_UP=>{q.choice=(q.choice+n-1)%n;InvalidateRect(d.grid,null(),0);return 0;}VK_TAB=>{let i=q.choice;accept(hwnd,s,i);return 0;}VK_ESCAPE=>{q.list.clear();InvalidateRect(d.grid,null(),0);return 0;}_=>{}}}
            match k{
                VK_ESCAPE=>{end(hwnd,s);return 0;}
                VK_RETURN if alt=>{send(e,0xc2,1,wide("\r\n").as_ptr() as isize);return 0;}
                VK_RETURN=>{if ctrl&&shift{commit(hwnd,p,false,true);return 0;}if commit(hwnd,p,ctrl,false)&&!ctrl{advance(hwnd,&mut *p,if shift{-1}else{1},0);}return 0;}
                VK_TAB if !ctrl=>{if commit(hwnd,p,false,false){advance(hwnd,&mut *p,0,if shift{-1}else{1});}return 0;}
                VK_F2=>{let q=d.typing.as_mut().unwrap();q.quick=!q.quick;q.point=None;return 0;}
                VK_F4 if !alt=>{let t=read(e);let at=caret(e);if let Some((a,b,..))=refs(&t,&d.b).into_iter().find(|r|r.0<=at&&r.1>=at){let old=part(&t,a,b);let (head,own)=old.rsplit_once('!').map_or((String::new(),old.as_str()),|v|(format!("{}!",v.0),v.1));if let Some(n)=calc::hold(own){let new=part(&t,0,a)+&head+&n+&part(&t,b,usize::MAX/2);let c=a+(head+&n).encode_utf16().count();d.quiet=true;write(d.cell,&new);write(d.field,&new);d.quiet=false;let c=place_in(&new,c);send(e,0xb1,c,c as isize);if let Some(q)=&mut d.typing{q.point=None;}place(s);repaint(hwnd,s);}}return 0;}
                VK_F9=>{let t=read(e);if let Some(f)=t.strip_prefix('=')&&let Ok(n)=calc::parse(f,&d.b){let q=d.typing.as_ref().unwrap();let v=d.b.value_of(q.sheet,q.at,&n).plain();s.status=format!("Result: {v}");InvalidateRect(hwnd,null(),0);}return 0;}
                VK_LEFT|VK_RIGHT|VK_UP|VK_DOWN|VK_PRIOR|VK_NEXT if !alt=>{
                    let (dr,dc)=match k{VK_LEFT=>(0,-1),VK_RIGHT=>(0,1),VK_UP=>(-1,0),VK_DOWN=>(1,0),VK_PRIOR=>(-10,0),_=>(10,0)};let pointing=d.typing.as_ref().is_some_and(|q|q.point.is_some());
                    if k!=VK_PRIOR&&k!=VK_NEXT&&(d.typing.as_ref().unwrap().quick||pointing)&&can_point(d){let q=d.typing.as_ref().unwrap();let (a,b)=q.point.map_or((q.at,q.at),|p|(p.2,p.3));let sheet=d.b.now().clone();let n=if ctrl{jump(&sheet,b,dr,dc)}else{next(&sheet,b,dr,dc)};let a=if shift{a}else{n};reveal(d,n);point(hwnd,s,a,n,None);return 0;}
                    if d.typing.as_ref().unwrap().quick&&!shift&&!ctrl{if commit(hwnd,p,false,false){let a=next(&desk(&mut *p).b.now().clone(),desk(&mut *p).at(),dr.signum(),dc);select(hwnd,&mut *p,a,false,false);}return 0;}}
                VK_BACK if ctrl=>{return 0;}
                _ if ctrl&&!alt&&k==65=>{send(e,0xb1,0,-1);return 0;}
                _ if ctrl&&!alt&&matches!(k,83|80|78|79|87)=>{let c=match k{83=>Cmd::Save,80=>Cmd::Print,78=>Cmd::New,79=>Cmd::Open,_=>Cmd::FileCloseDoc};if commit(hwnd,p,false,false){if k==87{tabs::close(hwnd);}else{command(hwnd,p,c);}}return 0;}
                _=>{}
            }
            if !matches!(k,VK_SHIFT|VK_CONTROL|VK_MENU)&&let Some(q)=&mut desk(&mut *p).typing{q.point=None;}
        }
        WM_CHAR if matches!(wp,9|27|1)||wp==13||wp==10=>return 0,
        WM_SYSCHAR if wp==13=>return 0,
        WM_LBUTTONDOWN=>{if let Some(q)=&mut desk(&mut *p).typing{q.point=None;q.quick=false;}}
        WM_MOUSEWHEEL=>{SendMessageW(desk(&mut *p).grid,msg,wp,lp);return 0;}
        WM_PASTE=>{let r=DefSubclassProc(e,msg,wp,lp);after_text(hwnd,&mut *p);return r;}
        _=>{}
    }
    let r=DefSubclassProc(e,msg,wp,lp);if IsWindow(hwnd)!=0&&(*p).book.is_some()&&desk(&mut *p).typing.is_some()&&(matches!(msg,WM_LBUTTONUP)||msg==WM_KEYDOWN&&matches!(k,VK_LEFT|VK_RIGHT|VK_HOME|VK_END)){after_text(hwnd,&mut *p);}r
}}

// ---- keys on the cells
unsafe fn key(hwnd:HWND,p:*mut State,k:u16)->bool{unsafe{
    let s=&mut *p;let (ctrl,shift,alt)=(GetKeyState(VK_CONTROL as i32)<0,GetKeyState(VK_SHIFT as i32)<0,GetKeyState(VK_MENU as i32)<0);let sh=|c:Sh|{command(hwnd,p,Cmd::Sh(c));true};let cmd=|c:Cmd|{command(hwnd,p,c);true};
    if s.things.pick.is_some()&&(!ctrl||matches!(k,VK_LEFT|VK_RIGHT|VK_UP|VK_DOWN))&&things::key(hwnd,p,WM_KEYDOWN,k as usize){return true;}let d=desk(s);
    if let Some(n)=d.preview{match k{VK_ESCAPE=>{return sh(Sh::Preview);}VK_NEXT|VK_DOWN|VK_RIGHT=>d.preview=Some(n+1),VK_PRIOR|VK_UP|VK_LEFT=>d.preview=Some(n.saturating_sub(1)),VK_HOME=>d.preview=Some(0),VK_END=>d.preview=Some(usize::MAX/2),80 if ctrl=>return cmd(Cmd::Print),_=>return false}InvalidateRect(d.grid,null(),0);return true;}
    let sheet=d.b.now().clone();let sp=d.spot();let from=if shift{sp.from}else{sp.cur};let page={let f=frame_of(d);((f.rows.len()-f.held.0).saturating_sub(1).max(1) as i64,(f.cols.len()-f.held.1).saturating_sub(1).max(1) as i64)};
    let arrow=match k{VK_LEFT=>Some((0,-1)),VK_RIGHT=>Some((0,1)),VK_UP=>Some((-1,0)),VK_DOWN=>Some((1,0)),_=>None};
    if alt&&k==VK_DOWN{return sh(Sh::List);}if let Some((dr,dc))=arrow&&!alt{d.turn=0;let mut a=if ctrl{jump(&sheet,from,dr,dc)}else{next(&sheet,from,dr,dc)};if shift&&!ctrl{let r=*sp.picked.last().unwrap();// Joined cells count as one when a selection grows.
            let mut n=from;for _ in 0..2000{let m=next(&sheet,n,dr,dc);if m==n{break;}n=m;if grown(&sheet,Rect::of(sp.cur,n))!=r{break;}}a=n;}select(hwnd,s,a,shift,false);if shift{reveal(desk(s),a);repaint(hwnd,s);}return true;}
    let used=sheet.used();
    match k{
        VK_HOME=>select(hwnd,s,if ctrl{(sheet.hold.0,sheet.hold.1)}else{(from.0,sheet.hold.1)},shift,false),VK_END if ctrl=>select(hwnd,s,(used.r1,used.c1),shift,false),
        VK_NEXT|VK_PRIOR if ctrl=>turn_sheet(hwnd,s,if k==VK_NEXT{1}else{-1}),
        VK_NEXT|VK_PRIOR=>{let by=if k==VK_NEXT{page.0}else{-page.0};let mut a=from;if alt{a.1=(a.1 as i64+if k==VK_NEXT{page.1}else{-page.1}).clamp(0,COLS as i64-1) as u32;scroll(d,0,if k==VK_NEXT{page.1}else{-page.1});}else{a.0=(a.0 as i64+by).clamp(0,ROWS as i64-1) as u32;scroll(d,by,0);}select(hwnd,s,a,shift,false);}
        VK_RETURN if !ctrl=>{let turn=d.turn;advance(hwnd,s,if shift{-1}else{1},0);let _=turn;}VK_TAB if !ctrl=>advance(hwnd,s,0,if shift{-1}else{1}),VK_TAB=>tabs::step(hwnd,if shift{-1}else{1}),
        VK_DELETE=>{return sh(Sh::Clear(1));}VK_BACK if ctrl=>{let a=sp.cur;reveal(d,a);repaint(hwnd,s);}VK_BACK=>begin(hwnd,s,Some(""),true),
        VK_F5 if GetKeyState(VK_MENU as i32)<0=>{return sh(Sh::Pivot(2));}VK_F2 if shift=>{return sh(Sh::Note);}VK_F2=>begin(hwnd,s,None,false),VK_F3 if shift=>{return sh(Sh::Function);}VK_F3=>{return cmd(Cmd::FindNext);}VK_F5=>{return cmd(Cmd::GoTo);}VK_F9=>{return sh(Sh::Calc);}VK_F11 if shift=>{return sh(Sh::SheetNew);}VK_F11=>{return cmd(Cmd::FullScreen);}VK_F12=>{return cmd(Cmd::SaveAs);}VK_F4 if ctrl=>{tabs::close(hwnd);}
        VK_ESCAPE=>{if d.ants.take().is_none()&&d.brush.take().is_none()&&!things::cancel(hwnd,s){return false;}s.status.clear();repaint(hwnd,s);}
        VK_SPACE if ctrl&&shift=>choose_all(hwnd,s),VK_SPACE if ctrl=>{let p=d.spot_mut();for r in &mut p.picked{r.r0=0;r.r1=ROWS-1;}moved_on(hwnd,s);}VK_SPACE if shift=>{let p=d.spot_mut();for r in &mut p.picked{r.c0=0;r.c1=COLS-1;}moved_on(hwnd,s);}
        187 if alt=>{return sh(Sh::Sum(0));}
        VK_OEM_PLUS|VK_ADD if ctrl=>{return sh(Sh::Insert);}VK_OEM_MINUS|VK_SUBTRACT if ctrl=>{return sh(Sh::Delete);}
        186 if ctrl=>{let t=if shift{number::code("h:mm AM/PM").number(number::now().fract(),15).text}else{number::code(number::short_date()).number(number::now().floor(),15).text};begin(hwnd,s,Some(&t),true);}
        192 if ctrl=>{return sh(Sh::Formulas);}
        65..=90|48..=57 if ctrl&&!alt=>{let c=match (k as u8,shift){(b'A',_)=>{let r=d.b.region(sheet.id,sp.cur);if r.single()||sp.picked==[r]{choose_all(hwnd,s);}else{let p=d.spot_mut();p.picked=vec![grown(&sheet,r)];moved_on(hwnd,s);}return true;}(b'C',_)=>Cmd::Copy,(b'X',_)=>Cmd::Cut,(b'V',true)=>Cmd::Sh(Sh::PasteAs),(b'V',_)=>Cmd::PasteText,(b'Z',_)=>Cmd::Undo,(b'Y',_)=>Cmd::Redo,(b'B'|b'2',_)=>Cmd::Bold,(b'I'|b'3',_)=>Cmd::Italic,(b'U'|b'4',_)=>Cmd::Underline,(b'5',_)=>Cmd::Strike,(b'S',true)=>Cmd::SaveAs,(b'S',_)=>Cmd::Save,(b'P',_)=>Cmd::Print,(b'F'|b'H',_)=>Cmd::Find,(b'N',_)=>Cmd::New,(b'O',_)=>Cmd::Open,(b'G',_)=>Cmd::GoTo,(b'K',_)=>Cmd::Link,(b'D',_)=>Cmd::Sh(Sh::FillTo(0)),(b'R',_)=>Cmd::Sh(Sh::FillTo(1)),(b'T',_)|(b'L',false)=>Cmd::Sh(Sh::Table),(b'L',true)=>Cmd::Sh(Sh::Filter),(b'E',_)=>Cmd::Center,(b'9',up)=>Cmd::Sh(if up{Sh::Show(true)}else{Sh::Hide(true)}),(b'0',up)=>Cmd::Sh(if up{Sh::Show(false)}else{Sh::Hide(false)}),(b'1',true)=>Cmd::Sh(Sh::Num(1)),(b'1',_)=>Cmd::Sh(Sh::Numbers),(b'W',_)=>{tabs::close(hwnd);return true;}_=>return false};return cmd(c);}
        _=>return false
    }true
}}
pub(super) unsafe fn choose_all(hwnd:HWND,s:&mut State){unsafe{let p=desk(s).spot_mut();p.picked=vec![Rect{r0:0,c0:0,r1:ROWS-1,c1:COLS-1}];moved_on(hwnd,s);}}

// ---- the mouse
/// The edge of a row or column heading at a point.
fn edge_at(f:&Frame,x:i32,y:i32,s:&Sheet)->Option<(bool,u32)>{let near=f.px(4.0);if !s.heads{return None;}if y>=f.bar&&y<f.y0&&x>=f.x0-near&&x<f.x1{let c=f.cols.iter().find(|c|(c.at+c.size-x).abs()<=near)?;let mut i=c.i;// Just right of the edge are hidden columns.
        if x>c.at+c.size&&i+1<COLS&&s.col_px(i+1)==0.0{while i+1<COLS&&s.col_px(i+1)==0.0{i+=1;}}return Some((true,i));}
    if x<f.x0&&y>=f.y0-near&&y<f.y1{let r=f.rows.iter().find(|r|(r.at+r.size-y).abs()<=near)?;let mut i=r.i;if y>r.at+r.size&&i+1<ROWS&&s.row_px(i+1)==0.0{while i+1<ROWS&&s.row_px(i+1)==0.0{i+=1;}}return Some((false,i));}None}
unsafe fn on_handle(d:&Desk,f:&Frame,x:i32,y:i32)->bool{let p=d.spot();if p.picked.len()!=1||d.typing.is_some()||d.brush.is_some(){return false;}let a=p.picked[0];if a.all_rows()||a.all_cols(){return false;}let e=frame_corner(f,&a);e.is_some_and(|(r,b)|(x-r).abs()<=f.px(5.0)&&(y-b).abs()<=f.px(5.0))}
fn frame_corner(f:&Frame,a:&Rect)->Option<(i32,i32)>{let q=f.rect(a)?;(f.rows.iter().any(|r|r.i==a.r1)&&f.cols.iter().any(|c|c.i==a.c1)).then_some((q.right,q.bottom))}
fn on_border(d:&Desk,f:&Frame,x:i32,y:i32)->bool{let p=d.spot();if p.picked.len()!=1||d.typing.is_some()||d.brush.is_some(){return false;}let Some(q)=f.rect(&p.picked[0]) else{return false};let n=f.px(3.0);let inside=x>=q.left-n&&x<=q.right+n&&y>=q.top-n&&y<=q.bottom+n;inside&&((x-q.left).abs()<=n||(x-q.right).abs()<=n||(y-q.top).abs()<=n||(y-q.bottom).abs()<=n)}
pub(super) unsafe fn down(hwnd:HWND,p:*mut State,x:i32,y:i32,twice:bool){unsafe{
    let s=&mut *p;let (ctrl,shift)=(GetKeyState(VK_CONTROL as i32)<0,GetKeyState(VK_SHIFT as i32)<0);let g=desk(s).grid;let o=offset(hwnd,desk(s));let d=desk(s);d.last=(x,y);
    if let Some(h)=d.hits.iter().rev().find(|h|x>=h.0.left&&x<h.0.right&&y>=h.0.top&&y<h.0.bottom).map(|h|h.1){match h{
        Hit::List(i)=>{accept(hwnd,s,i);focus(s);}Hit::Accept=>{commit(hwnd,p,false,false);}Hit::Cancel=>end(hwnd,s),Hit::TabsLeft=>{d.first_tab=d.first_tab.saturating_sub(1);InvalidateRect(g,null(),0);}Hit::TabsRight=>{d.first_tab+=1;InvalidateRect(g,null(),0);}
        Hit::Function=>command(hwnd,p,Cmd::Sh(Sh::Function)),Hit::NewTab=>if settle(hwnd,p){command(hwnd,p,Cmd::Sh(Sh::SheetNew));},Hit::Names=>if settle(hwnd,p){command(hwnd,p,Cmd::Sh(Sh::NameList));},Hit::Pivot(h)=>pivots::pressed(hwnd,p,h,x,y),Hit::Arrow=>command(hwnd,p,Cmd::Sh(Sh::List)),Hit::Filter(a)=>if settle(hwnd,p){select(hwnd,&mut *p,a,false,false);command(hwnd,p,Cmd::Sh(Sh::FilterHere));}}return;}
    let f=frame_of(d);if y>=f.y1{if let Some(id)=d.tabs.iter().find(|t|x>=t.0.left&&x<t.0.right).map(|t|t.1){let pointing=can_point(d);if !pointing&&!settle(hwnd,p){return;}let s=&mut *p;if desk(s).id()!=id{show_sheet(hwnd,s,id);if pointing{focus(s);}else{SetFocus(g);}return;}if twice{command(hwnd,p,Cmd::Sh(Sh::SheetName));return;}desk(s).drag=Some(Drag::Tab{id,x,moved:false});SetCapture(g);SetFocus(g);return;}}
    let d=desk(&mut *p);if d.preview.is_some(){SetFocus(g);return;}let sheet=d.b.now().clone();for (i,(track,thumb)) in thumbs(&sheet,&d.spot(),&f).into_iter().enumerate(){if x>=track.left&&x<track.right&&y>=track.top&&y<track.bottom{let v=i==0;let (at,a,b)=if v{(y,thumb.top,thumb.bottom)}else{(x,thumb.left,thumb.right)};if at>=a&&at<b{d.drag=Some(Drag::Thumb{down:v,off:at-a});SetCapture(g);}else{let by=if at<a{-1}else{1};let n=if v{f.rows.len()-f.held.0}else{f.cols.len()-f.held.1}.max(2) as i64-1;scroll(d,if v{by*n}else{0},if v{0}else{by*n});place(&mut *p);}InvalidateRect(g,null(),0);return;}}
    if y<f.bar||y>=f.y1||x>=f.x1||!sheet.is_cells(){return;}
    if let Some((col,i))=edge_at(&f,x,y,&sheet){if !settle(hwnd,p){return;}if twice{command(hwnd,p,Cmd::Sh(Sh::Best(col,i)));return;}let d=desk(&mut *p);d.drag=Some(Drag::Size{col,i,start:if col{x}else{y},was:if col{sheet.col_px(i)}else{sheet.row_px(i)}});SetCapture(g);return;}
    let a=f.near(x,y);
    if can_point(d)&&f.on_cells(x,y){let from=if shift{d.typing.as_ref().and_then(|q|q.point).map_or(a,|p|p.2)}else{if ctrl&&let Some(q)=&mut d.typing&&q.point.take().is_some(){let e=if GetFocus()==d.field{d.field}else{d.cell};send(e,0xc2,1,wide(",").as_ptr() as isize);}a};point(hwnd,&mut *p,from,a,None);desk(&mut *p).drag=Some(Drag::Point);SetCapture(g);return;}
    if can_point(d){let r=if x<f.x0{Rect{r0:a.0,r1:a.0,c0:0,c1:COLS-1}}else{Rect{r0:0,r1:ROWS-1,c0:a.1,c1:a.1}};point(hwnd,&mut *p,a,a,Some(r));return;}
    if !settle(hwnd,p){return;}let s=&mut *p;SetFocus(g);
    if f.on_cells(x,y)&&(s.things.draw.is_some()||!sheet.items.is_empty())&&things::press(hwnd,p,x+o.0,y+o.1){return;}let s=&mut *p;let d=desk(s);d.turn=0;
    if !f.on_cells(x,y){if x<f.x0&&y<f.y0{choose_all(hwnd,s);return;}let col=y<f.y0;if s.things.pick.is_some(){unpick(s);}let d=desk(s);let q=d.spot_mut();let r=if col{Rect{r0:0,r1:ROWS-1,c0:a.1,c1:a.1}}else{Rect{r0:a.0,r1:a.0,c0:0,c1:COLS-1}};if shift{let c=q.cur;*q.picked.last_mut().unwrap()=if col{Rect{c0:c.1.min(a.1),c1:c.1.max(a.1),..r}}else{Rect{r0:c.0.min(a.0),r1:c.0.max(a.0),..r}};}else{q.cur=if col{(q.top.0,a.1)}else{(a.0,q.top.1)};if ctrl{q.picked.push(r);}else{q.picked=vec![r];}}d.drag=Some(Drag::Heads(col));SetCapture(g);moved_on(hwnd,s);return;}
    if on_handle(d,&f,x,y){if twice{command(hwnd,p,Cmd::Sh(Sh::FillTo(2)));return;}let r=d.area();d.drag=Some(Drag::Fill(r));SetCapture(g);return;}
    if !shift&&on_border(d,&f,x,y){let q=d.area();let inside=q.has(a);let from=(a.0.clamp(q.r0,q.r1),a.1.clamp(q.c0,q.c1));let _=inside;d.over=Some((from,x,y));d.drag=Some(Drag::Move{by:(0,0)});SetCapture(g);return;}
    if ctrl&&sheet.links.iter().any(|l|l.area.has(a)){select(hwnd,s,a,false,false);command(hwnd,p,Cmd::Sh(Sh::LinkOpen));return;}
    if twice&&sheet.pivots.iter().any(|q|q.why.is_empty()&&!q.data.is_empty()&&a.0>=q.rect.r0+q.heads.0&&a.1>=q.rect.c0+q.heads.1&&q.rect.has(a)){select(hwnd,s,a,false,false);command(hwnd,p,Cmd::Sh(Sh::Pivot(13)));return;}
    if twice{select(hwnd,s,a,false,false);begin(hwnd,s,None,false);return;}desk(s).drag=Some(Drag::Pick);select(hwnd,s,a,shift,ctrl);SetCapture(g);
}}
pub(super) unsafe fn drag(hwnd:HWND,s:&mut State,x:i32,y:i32){unsafe{
    let d=desk(s);d.last=(x,y);let Some(g)=d.drag else{return};let f=frame_of(d);let sheet=d.b.now().clone();let grid=d.grid;
    // Pulling over the edge moves the sheet along.
    if matches!(g,Drag::Pick|Drag::Heads(_)|Drag::Fill(_)|Drag::Move{..}|Drag::Point){let by=((y>=f.y1) as i64-(y<f.y0) as i64,(x>=f.x1) as i64-(x<f.x0) as i64);let by=match g{Drag::Heads(true)=>(0,by.1),Drag::Heads(false)=>(by.0,0),_=>by};if by!=(0,0){scroll(d,by.0,by.1);SetTimer(grid,1,60,None);}else{KillTimer(grid,1);}}
    let f=frame_of(d);let a=f.near(x,y);
    match g{
        Drag::Pick=>{select(hwnd,s,a,true,false);}Drag::Point=>{let from=desk(s).typing.as_ref().and_then(|q|q.point).map_or(a,|p|p.2);point(hwnd,s,from,a,None);}
        Drag::Heads(col)=>{let q=d.spot_mut();let c=q.cur;*q.picked.last_mut().unwrap()=if col{Rect{r0:0,r1:ROWS-1,c0:c.1.min(a.1),c1:c.1.max(a.1)}}else{Rect{c0:0,c1:COLS-1,r0:c.0.min(a.0),r1:c.0.max(a.0)}};moved_on(hwnd,s);}
        Drag::Size{col,i,start,was}=>{let new=(was+(if col{x}else{y}-start) as f32/f.k).max(0.0);s.status=if col{format!("Width: {:.2} ({} pixels)",px_width(new.max(5.0))-0.0,new.round())}else{format!("Height: {:.2} ({} pixels)",new*0.75,new.round())};let _=i;InvalidateRect(hwnd,null(),0);let dc=GetDC(grid);RedrawWindow(grid,null(),null_mut(),RDW_INVALIDATE|RDW_UPDATENOW);if col{block(dc,x,f.bar,x+1,f.y1,0x5c6472);}else{block(dc,0,y,f.x1,y+1,0x5c6472);}ReleaseDC(grid,dc);}
        Drag::Fill(_)=>{let r=d.area();let (dy,dx)=(if a.0>r.r1{a.0-r.r1}else{r.r0.saturating_sub(a.0)},if a.1>r.c1{a.1-r.c1}else{r.c0.saturating_sub(a.1)});let q=if r.has(a){Rect{r1:a.0,..r}}else if dy>=dx{Rect{r0:r.r0.min(a.0),r1:r.r1.max(a.0),..r}}else{Rect{c0:r.c0.min(a.1),c1:r.c1.max(a.1),..r}};d.drag=Some(Drag::Fill(q));repaint(hwnd,s);}
        Drag::Move{..}=>{if let Some((o,..))=d.over{let by=(a.0 as i64-o.0 as i64,a.1 as i64-o.1 as i64);let r=d.area();let by=((by.0).max(-(r.r0 as i64)),(by.1).max(-(r.c0 as i64)));d.drag=Some(Drag::Move{by});if let Some(m)=moved(&r,by){s.status=format!("Move to {}. Hold Ctrl to copy.",m.name());}repaint(hwnd,s);}}
        Drag::Thumb{down,off}=>{let sp=d.spot();let (track,t)=thumbs(&sheet,&sp,&f)[if down{0}else{1}];let e=extent(&sheet,&sp,&f);let (at,from,room,shown,end,hold)=if down{(y-off,track.top,(track.bottom-track.top)-(t.bottom-t.top),f.rows.len()-f.held.0,e.0,sheet.hold.0)}else{(x-off,track.left,(track.right-track.left)-(t.right-t.left),f.cols.len()-f.held.1,e.1,sheet.hold.1)};let all=(end-hold.min(end)+1) as f32-shown as f32;let v=hold+((at-from) as f32/room.max(1) as f32*all.max(1.0)).round().clamp(0.0,all.max(0.0)) as u32;let q=d.spot_mut();if down{q.top.0=v.min(ROWS-1);}else{q.top.1=v.min(COLS-1);}place(s);InvalidateRect(grid,null(),0);}
        Drag::Field(mut g)=>{g.moved|=(x-g.start.0).abs()+(y-g.start.1).abs()>6;d.drag=Some(Drag::Field(g));InvalidateRect(grid,null(),0);}
        Drag::Tab{id,x:from,moved}=>{let far=moved||(x-from).abs()>6;d.drag=Some(Drag::Tab{id,x:if far{x}else{from},moved:far});InvalidateRect(grid,null(),0);}
    }
}}
pub(super) unsafe fn up(hwnd:HWND,p:*mut State,x:i32,y:i32){unsafe{
    let s=&mut *p;let d=desk(s);let Some(g)=d.drag.take() else{return};let grid=d.grid;KillTimer(grid,1);ReleaseCapture();let f=frame_of(d);let k=f.k;let ctrl=GetKeyState(VK_CONTROL as i32)<0;let id=d.id();let area=d.area();
    match g{
        Drag::Size{col,i,start,was}=>{s.status.clear();if (if col{x}else{y}-start).abs()<2{repaint(hwnd,s);return;}let new=(was+(if col{x}else{y}-start) as f32/k).max(0.0).round();let d=desk(s);let full=d.picked().into_iter().filter(|r|if col{r.all_rows()&&r.c0<=i&&r.c1>=i}else{r.all_cols()&&r.r0<=i&&r.r1>=i}).next();let (a,b)=full.map_or((i,i),|r|if col{(r.c0,r.c1)}else{(r.r0,r.r1)});tools::set_size(hwnd,p,col,a,b,Some(new));}
        Drag::Fill(to)=>{if to==area{repaint(hwnd,s);return;}let back=to.inside(&area);let ok=if back{let gone=Rect{r0:to.r1+1,..area};run(hwnd,p,"Clear",|b,id,_|b.clear(id,&[gone],1)).is_some()}else{run(hwnd,p,"Fill",|b,id,_|b.fill(id,area,to,if ctrl{1}else{0})).is_some()};if ok{let s=&mut *p;desk(s).spot_mut().picked=vec![to];moved_on(hwnd,s);s.status=if back{"Cells cleared."}else if ctrl{"Cells copied."}else{"Cells filled. Hold Ctrl to copy instead of counting on."}.into();InvalidateRect(hwnd,null(),0);}}
        Drag::Move{by}=>{d.over=None;s.status.clear();if by==(0,0){let a=f.near(x,y);select(hwnd,s,a,false,false);return;}let Some(to)=moved(&area,by) else{repaint(hwnd,s);return};let sheet=desk(s).b.now().clone();
            if !ctrl&&book_ops::minus(to,area).iter().any(|r|r.count()<2_000_000&&sheet.rows.range(r.r0..=r.r1).any(|(_,w)|w.cells.iter().any(|c|c.0>=r.c0&&c.0<=r.c1&&!c.1.v.is_empty())))&&MessageBoxW(hwnd,wide("There is something in the cells you move to. Replace it?").as_ptr(),wide("Move cells").as_ptr(),MB_YESNO|MB_ICONQUESTION)!=IDYES{repaint(hwnd,s);return;}
            let done=if ctrl{run(hwnd,p,"Copy cells",|b,id,_|{let c=b.copy(id,area,false)?;b.paste(&c,id,Rect::one(to.start()),Way::ALL)})}else{run(hwnd,p,"Move cells",|b,id,_|b.carry(id,area,id,to.start()))};if done.is_some(){choose_area(hwnd,&mut *p,to);}}
        Drag::Field(g)=>{pivots::dropped(hwnd,p,g,x,y);return;}
        Drag::Tab{moved:true,..}=>{let d=desk(s);if let Some(n)=drop_tab(d,x){let Drag::Tab{id:own,..}=g else{return};let before=d.tabs.get(n).map(|t|t.1);tools::move_sheet(hwnd,p,own,before);}}
        Drag::Pick=>{bar(s);if desk(s).brush.is_some(){tools::paint_brush(hwnd,p);}}Drag::Heads(_)=>{if desk(s).brush.is_some(){tools::paint_brush(hwnd,p);}}_=>{}
    }let _=id;if IsWindow(hwnd)!=0&&(*p).book.is_some(){repaint(hwnd,&*p);}
}}
unsafe fn pointer(hwnd:HWND,s:&mut State,x:i32,y:i32)->windows_sys::core::PCWSTR{unsafe{
    let o=offset(hwnd,desk(s));let d=desk(s);if d.preview.is_some()||d.hits.iter().any(|h|x>=h.0.left&&x<h.0.right&&y>=h.0.top&&y<h.0.bottom){return IDC_ARROW;}let f=frame_of(d);let sheet=d.b.now().clone();if let Some((c,_))=edge_at(&f,x,y,&sheet){return if c{IDC_SIZEWE}else{IDC_SIZENS};}if !f.on_cells(x,y)||!sheet.is_cells(){return IDC_ARROW;}
    if d.typing.is_none()&&let Some(c)=things::over(hwnd,s,x+o.0,y+o.1){return c;}let d=desk(s);if on_handle(d,&f,x,y){return IDC_CROSS;}if on_border(d,&f,x,y){return IDC_SIZEALL;}if GetKeyState(VK_CONTROL as i32)<0&&sheet.links.iter().any(|l|l.area.has(f.near(x,y))){return IDC_HAND;}IDC_ARROW
}}
pub(super) unsafe fn menu(hwnd:HWND,p:*mut State,x:i32,y:i32){unsafe{
    if !settle(hwnd,p){return;}let s=&mut *p;let o=offset(hwnd,desk(s));let d=desk(s);if d.preview.is_some(){return;}let f=frame_of(d);let go=|list:&[(&str,Cmd)]|{let n:Vec<&str>=list.iter().map(|l|l.0).collect();if let Some(i)=dropdown::simple(hwnd,&n,None,None){command(hwnd,p,list[i].1);}};
    if y>=f.y1{if let Some(id)=d.tabs.iter().find(|t|x>=t.0.left&&x<t.0.right).map(|t|t.1){show_sheet(hwnd,s,id);go(&[("Rename",Cmd::Sh(Sh::SheetName)),("New sheet",Cmd::Sh(Sh::SheetNew)),("Make a copy",Cmd::Sh(Sh::SheetCopy)),("Move left",Cmd::Sh(Sh::SheetMove(-1))),("Move right",Cmd::Sh(Sh::SheetMove(1))),("Colour",Cmd::Sh(Sh::SheetColor)),("Hide",Cmd::Sh(Sh::SheetHide)),("Show hidden sheets",Cmd::Sh(Sh::SheetShow)),("Protect sheet",Cmd::Sh(Sh::Protect)),("Delete",Cmd::Sh(Sh::SheetDelete))]);}return;}
    if x>=f.x1||y<f.bar||!d.b.now().is_cells(){return;}let a=f.near(x,y);if f.on_cells(x,y){if let Some(c)=things::object_at(hwnd,s,x+o.0,y+o.1){if s.things.pick.as_ref().is_none_or(|k|k.cp!=c)&&!s.things.more.contains(&c){choose(hwnd,s,&[c]);}let chart=s.things.pick.as_ref().is_some_and(|k|k.object.chart().is_some());let mut v=vec![("Cut",Cmd::Cut),("Copy",Cmd::Copy),("Paste",Cmd::PasteText)];if chart{v.push(("Data",Cmd::Obj(things::Ob::Data)));v.push(("Chart type",Cmd::Obj(things::Ob::Kind)));}v.extend([("Order",Cmd::Obj(things::Ob::Order)),("Size",Cmd::Obj(things::Ob::Size)),("Alternative text",Cmd::Obj(things::Ob::Alt)),("Save as picture",Cmd::Obj(things::Ob::Export)),("Delete",Cmd::Obj(things::Ob::Delete))]);go(&v);return;}}
    let col=y<f.y0;let row=x<f.x0&&!col;let d=desk(s);let r=if col{Rect{r0:0,r1:ROWS-1,c0:a.1,c1:a.1}}else if row{Rect{r0:a.0,r1:a.0,c0:0,c1:COLS-1}}else{Rect::one(a)};if !d.picked().iter().any(|q|r.inside(q)){if col||row{let q=d.spot_mut();q.picked=vec![r];q.cur=(if col{q.top.0}else{a.0},if row{q.top.1}else{a.1});moved_on(hwnd,s);}else{select(hwnd,s,a,false,false);}}
    if col||row{go(&[("Cut",Cmd::Cut),("Copy",Cmd::Copy),("Paste",Cmd::PasteText),("Insert",Cmd::Sh(Sh::Insert)),("Delete",Cmd::Sh(Sh::Delete)),("Clear contents",Cmd::Sh(Sh::Clear(1))),(if col{"Column width"}else{"Row height"},Cmd::Sh(Sh::Format(if col{0}else{1}))),("Best size",Cmd::Sh(Sh::Format(if col{2}else{3}))),("Hide",Cmd::Sh(Sh::Hide(row))),("Show",Cmd::Sh(Sh::Show(row))),("Group",Cmd::Sh(Sh::Group(true)))]);}
    else{let sheet=desk(s).b.now().clone();let mut v=vec![("Cut",Cmd::Cut),("Copy",Cmd::Copy),("Paste",Cmd::PasteText),("Paste special",Cmd::Sh(Sh::PasteAs)),("Insert cells",Cmd::Sh(Sh::Insert)),("Delete cells",Cmd::Sh(Sh::Delete)),("Clear contents",Cmd::Sh(Sh::Clear(1))),("Sort",Cmd::Sh(Sh::Sort)),("Filter",Cmd::Sh(Sh::Filter)),(if sheet.notes.contains_key(&a){"Edit note"}else{"Add note"},Cmd::Sh(Sh::Note)),("Number format",Cmd::Sh(Sh::Numbers)),("Name this range",Cmd::Sh(Sh::NameNew)),("Link",Cmd::Link)];if let Some(i)=desk(s).b.pivot_at(sheet.id,a){v=vec![("Copy",Cmd::Copy),("Refresh",Cmd::Sh(Sh::Pivot(2)))];if sheet.pivots[i].field_at(a).is_some(){v.push(("Choose entries",Cmd::Sh(Sh::FilterHere)));}v.extend([("Show the rows",Cmd::Sh(Sh::Pivot(13))),("Arrange fields",Cmd::Sh(Sh::Pivot(15))),("Fields panel",Cmd::Sh(Sh::Pivot(1))),("Delete pivot table",Cmd::Sh(Sh::Pivot(14)))]);}if sheet.links.iter().any(|l|l.area.has(a)){v.push(("Open link",Cmd::Sh(Sh::LinkOpen)));}go(&v);}
}}
pub(super) unsafe extern "system" fn grid_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
    let hwnd=GetParent(h);let p=tabs::state(hwnd);if p.is_null()||(*p).book.as_ref().is_none_or(|d|d.grid!=h){return DefWindowProcW(h,msg,wp,lp);}let (x,y)=(lp as i16 as i32,(lp>>16) as i16 as i32);
    match msg{
        WM_ERASEBKGND=>1,
        WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(h,&mut ps);let mut r:RECT=std::mem::zeroed();GetClientRect(h,&mut r);let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,r.right.max(1),r.bottom.max(1));let old=SelectObject(mem,bmp);paint(mem,hwnd,&mut *p);BitBlt(dc,0,0,r.right,r.bottom,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);EndPaint(h,&ps);0},
        WM_CTLCOLOREDIT=>{let s=&mut *p;let t=theme(s.dark);let d=desk(s);let own=lp as HWND==d.cell;let (ink,back)=if own{(0x111111,0xffffff)}else{(t.ink,t.ribbon)};let dc=wp as HDC;SetTextColor(dc,rgb(ink));SetBkColor(dc,rgb(back));SetDCBrushColor(dc,rgb(back));GetStockObject(DC_BRUSH) as isize},
        WM_COMMAND=>{let (id,code)=(wp&0xffff,(wp>>16)&0xffff);let s=&mut *p;let d=desk(s);if d.quiet{return 0;}
            if code==0x0100&&id==2&&d.typing.is_none(){begin(hwnd,s,None,false);if desk(s).typing.is_none(){SetFocus(h);}}
            else if code==EN_CHANGE as usize&&(id==1||id==2)&&d.typing.is_some(){let (from,to)=if id==1{(d.cell,d.field)}else{(d.field,d.cell)};d.quiet=true;let t=read(from);write(to,&t);d.quiet=false;after_text(hwnd,s);}0},
        WM_LBUTTONDOWN|WM_LBUTTONDBLCLK=>{tabs::used(hwnd);down(hwnd,p,x,y,msg==WM_LBUTTONDBLCLK);0},
        WM_MOUSEMOVE=>{let s=&mut *p;if desk(s).drag.is_some(){drag(hwnd,s,x,y);return 0;}let d=desk(s);let hot=d.hits.iter().rev().find(|h|x>=h.0.left&&x<h.0.right&&y>=h.0.top&&y<h.0.bottom).map(|h|h.1);let f=frame_of(d);let sheet=d.b.now();let over=(d.preview.is_none()&&f.on_cells(x,y)).then(||f.near(x,y)).filter(|a|sheet.notes.contains_key(a)||sheet.links.iter().any(|l|l.area.has(*a))).map(|a|(a,x,y));if hot!=d.hot||over.map(|o|o.0)!=d.over.map(|o|o.0){d.hot=hot;d.over=over;InvalidateRect(h,null(),0);}if s.hover.take().is_some(){InvalidateRect(hwnd,null(),0);}let mut t:TRACKMOUSEEVENT=std::mem::zeroed();t.cbSize=std::mem::size_of::<TRACKMOUSEEVENT>() as u32;t.dwFlags=TME_LEAVE;t.hwndTrack=h;TrackMouseEvent(&mut t);0},
        0x02a3=>{let d=desk(&mut *p);if d.drag.is_none()&&(d.over.take().is_some()|d.hot.take().is_some()){InvalidateRect(h,null(),0);}0},
        WM_LBUTTONUP=>{up(hwnd,p,x,y);0},
        WM_CAPTURECHANGED=>{let d=desk(&mut *p);if lp as HWND!=h&&d.drag.take().is_some(){KillTimer(h,1);InvalidateRect(h,null(),0);}0},
        WM_TIMER if wp==1=>{let s=&mut *p;let (x,y)=desk(s).last;if desk(s).drag.is_some(){drag(hwnd,s,x,y);}else{KillTimer(h,1);}0},
        WM_RBUTTONUP=>{menu(hwnd,p,x,y);0},
        WM_SETCURSOR if wp as HWND==h&&(lp&0xffff)==HTCLIENT as isize=>{let mut q:POINT=std::mem::zeroed();GetCursorPos(&mut q);ScreenToClient(h,&mut q);let c=pointer(hwnd,&mut *p,q.x,q.y);SetCursor(LoadCursorW(null_mut(),c));1},
        WM_MOUSEWHEEL|0x020e=>{let by=(wp>>16) as i16 as i64;if GetKeyState(VK_CONTROL as i32)<0{command(hwnd,p,if by>0{Cmd::ZoomIn}else{Cmd::ZoomOut});return 0;}let s=&mut *p;let d=desk(s);if let Some(n)=d.preview{d.preview=Some(if by>0{n.saturating_sub(1)}else{n+1});InvalidateRect(h,null(),0);return 0;}let n=if by.abs()>=120{by/40}else{by.signum()};if matches!(d.hot,Some(Hit::Pivot(_))){d.roll-=n as i32;InvalidateRect(h,null(),0);return 0;}if msg!=WM_MOUSEWHEEL{scroll(d,0,n);}else if GetKeyState(VK_SHIFT as i32)<0{scroll(d,0,-n);}else{scroll(d,-n,0);}d.over=None;place(s);InvalidateRect(h,null(),0);0},
        WM_KEYDOWN|WM_SYSKEYDOWN=>{if key(hwnd,p,wp as u16){0}else{DefWindowProcW(h,msg,wp,lp)}},
        WM_CHAR=>{let s=&mut *p;if desk(s).typing.is_some(){let e=desk(s).cell;SendMessageW(e,msg,wp,lp);return 0;}if wp<32||wp==127||GetKeyState(VK_CONTROL as i32)<0&&GetKeyState(VK_MENU as i32)>=0{return 0;}if s.things.pick.is_some(){things::key(hwnd,p,msg,wp);return 0;}let t=String::from_utf16_lossy(&[wp as u16]);begin(hwnd,s,Some(&t),true);0},
        WM_SETFOCUS|WM_KILLFOCUS=>{InvalidateRect(h,null(),0);0},
        WM_GETDLGCODE=>0x87,
        _=>DefWindowProcW(h,msg,wp,lp)
    }
}}
