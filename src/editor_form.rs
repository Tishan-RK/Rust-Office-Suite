//! Small themed dialogs: a list of named values, and a data sheet for charts.
use super::*;
pub(super) enum Field<'a>{Line(&'a str,String),Area(&'a str,String),Check(&'a str,bool)}
const ROW:i32=42;const TALL:i32=126;const LABEL:i32=128;
enum Body{Values{rows:Vec<(String,u8,i32)>,edits:Vec<HWND>,checks:Vec<bool>},Sheet{data:Vec<Vec<String>>,at:(usize,usize),top:(usize,usize),edit:HWND}}
struct Form{title:String,note:String,dark:bool,w:i32,h:i32,body:Body,hits:Vec<(RECT,Hit)>,hover:Option<Hit>,done:Option<bool>,font:HFONT}
#[derive(Clone,Copy,PartialEq,Debug)]enum Hit{Ok,Cancel,Check(usize),Cell(usize,usize),AddRow,AddCol,DropRow,DropCol,Paste}
const CELL_W:i32=104;const CELL_H:i32=27;const HEAD:i32=36;const COLS:usize=6;const ROWS:usize=11;
impl Form{
    fn draw(&mut self,c:&Canvas){
        let t=theme(self.dark);c.box_fill(0,0,self.w,self.h,t.ribbon,0);c.outline(0,0,self.w,self.h,0,t.edge);c.text(18,8,self.w-36,30,&self.title,15,t.ink,600,DT_LEFT);self.hits.clear();let mut hits=vec![];
        let press=|c:&Canvas,hits:&mut Vec<(RECT,Hit)>,x:i32,y:i32,w:i32,text:&str,hit:Hit,main:bool|{let hot=self.hover==Some(hit);let fill=if main{t.accent}else{t.hover};c.box_fill(x,y,w,30,if hot{blend(fill,t.ink,12)}else{fill},4);c.text(x,y,w,30,text,12,if main{if self.dark{0x101113}else{WHITE}}else{t.ink},if main{600}else{400},DT_CENTER);hits.push((c.rect(x,y,w,30),hit));};
        match &self.body{
            Body::Values{rows,checks,..}=>{let mut y=50;let mut k=0;for (label,kind,h) in rows{match kind{2=>{let on=checks[k];c.box_fill(LABEL+18,y+7,18,18,if on{t.accent}else{t.ribbon},4);c.outline(LABEL+18,y+7,18,18,4,if on{t.accent}else{t.muted});if on{let ink=if self.dark{0x101113}else{WHITE};c.line(LABEL+22,y+16,LABEL+26,y+20,ink,2);c.line(LABEL+26,y+20,LABEL+32,y+12,ink,2);}c.text(LABEL+46,y,self.w-LABEL-60,32,label,12,t.ink,400,DT_LEFT);hits.push((c.rect(LABEL+18,y,self.w-LABEL-36,32),Hit::Check(k)));k+=1;},
                _=>{c.text(18,y,LABEL-8,30,label,12,t.muted,400,DT_LEFT);c.outline(LABEL+18,y,self.w-LABEL-36,h-12,4,t.edge);}}y+=h;}}
            Body::Sheet{data,at,top,..}=>{
                let cols=data[0].len();for r in 0..ROWS+1{for k in 0..COLS+1{let (x,y)=(18+if k==0{0}else{HEAD+(k as i32-1)*CELL_W},48+r as i32*CELL_H);if r==0||k==0{if k>0&&top.1+k-1<cols+1||k==0{let w=if k==0{HEAD}else{CELL_W};c.box_fill(x,y,w,CELL_H,t.hover,0);let s=if k==0&&r==0{String::new()}else if k==0{if top.0+r-1<=data.len(){(top.0+r).to_string()}else{String::new()}}else{letters(top.1+k-1)};c.text(x,y,w,CELL_H,&s,11,t.muted,400,DT_CENTER);}continue;}
                    let (i,j)=(top.0+r-1,top.1+k-1);let real=i<data.len()&&j<cols;if i>data.len()||j>cols{continue;}let v=data.get(i).and_then(|v|v.get(j)).map(String::as_str).unwrap_or("");c.outline(x,y,CELL_W,CELL_H,0,if real{t.line}else{blend(t.ribbon,t.line,45)});let number=v.trim().parse::<f64>().is_ok();
                    c.text(x+6,y,CELL_W-12,CELL_H,v,12,t.ink,if i==0||j==0{600}else{400},if number&&i>0{DT_RIGHT}else{DT_LEFT});if (i,j)==*at{c.outline(x,y,CELL_W+1,CELL_H+1,0,t.accent);c.outline(x+1,y+1,CELL_W-1,CELL_H-1,0,t.accent);}hits.push((c.rect(x,y,CELL_W,CELL_H),Hit::Cell(i,j)));}}
                let y=48+(ROWS as i32+1)*CELL_H+10;let mut x=18;for (n,h,w) in [("Add row",Hit::AddRow,76),("Add column",Hit::AddCol,92),("Delete row",Hit::DropRow,86),("Delete column",Hit::DropCol,104),("Paste cells",Hit::Paste,92)]{press(c,&mut hits,x,y,w,n,h,false);x+=w+6;}
            }
        }
        let lines:Vec<&str>=self.note.split('\n').collect();if lines.len()<2{c.text(18,self.h-46,self.w-230,30,&self.note,11,t.muted,400,DT_LEFT);}else{for (i,l) in lines.iter().enumerate(){c.text(18,self.h-58-(lines.len()-i) as i32*18,self.w-36,18,l,11,t.muted,400,DT_LEFT);}}press(c,&mut hits,self.w-196,self.h-46,86,"OK",Hit::Ok,true);press(c,&mut hits,self.w-104,self.h-46,86,"Cancel",Hit::Cancel,false);self.hits=hits;
    }
}
fn letters(mut i:usize)->String{let mut s=String::new();loop{s.insert(0,(b'A'+(i%26) as u8) as char);if i<26{return s;}i=i/26-1;}}
unsafe fn read(h:HWND)->String{unsafe{let n=GetWindowTextLengthW(h).max(0) as usize;let mut b=vec![0u16;n+1];let n=GetWindowTextW(h,b.as_mut_ptr(),n as i32+1).max(0) as usize;String::from_utf16_lossy(&b[..n])}}
impl Form{
    /// Take over what was typed into the current cell.
    unsafe fn store(&mut self){unsafe{if let Body::Sheet{data,at,edit,..}=&mut self.body{let t=read(*edit);let real=data.get(at.0).and_then(|r|r.get(at.1)).is_some();if !real&&t.is_empty(){return;}
        if at.0>=data.len(){let n=data[0].len();data.push(vec![String::new();n]);}if at.1>=data[0].len(){for r in data.iter_mut(){r.push(String::new());}}data[at.0][at.1]=t;}}}
    unsafe fn go(&mut self,h:HWND,row:usize,col:usize){unsafe{self.store();if let Body::Sheet{data,at,top,edit}=&mut self.body{
        *at=(row.min(data.len()).min(500),col.min(data[0].len()).min(25));top.0=top.0.min(at.0).max((at.0+1).saturating_sub(ROWS));top.1=top.1.min(at.1).max((at.1+1).saturating_sub(COLS));let v=data.get(at.0).and_then(|r|r.get(at.1)).cloned().unwrap_or_default();
        SetWindowTextW(*edit,wide(&v).as_ptr());let dpi=GetDpiForWindow(h).max(96) as i32;let p=|v:i32|v*dpi/96;MoveWindow(*edit,p(18+HEAD+(at.1-top.1) as i32*CELL_W+4),p(48+(at.0-top.0+1) as i32*CELL_H+5),p(CELL_W-8),p(CELL_H-9),1);send(*edit,0xb1,0,-1);SetFocus(*edit);}InvalidateRect(h,null(),0);}}
    unsafe fn act(&mut self,h:HWND,hit:Hit){unsafe{
        match hit{Hit::Ok=>{self.store();self.done=Some(true);},Hit::Cancel=>self.done=Some(false),Hit::Check(i)=>{if let Body::Values{checks,..}=&mut self.body{checks[i]=!checks[i];}},Hit::Cell(r,c)=>return self.go(h,r,c),
            Hit::Paste=>{if let Some(t)=extras::clipboard_text(h){self.paste(h,&t);}},
            _=>{self.store();let mut to=(0,0);if let Body::Sheet{data,at,edit,..}=&mut self.body{let n=data[0].len();let (r,c)=(at.0.min(data.len()-1),at.1.min(n-1));match hit{Hit::AddRow if data.len()<500=>{data.insert(r+1,vec![String::new();n]);to=(r+1,c);},Hit::AddCol if n<26=>{for v in data.iter_mut(){v.insert(c+1,String::new());}to=(r,c+1);},Hit::DropRow if data.len()>2=>{data.remove(r);to=(r.min(data.len()-1),c);},Hit::DropCol if n>2=>{for v in data.iter_mut(){v.remove(c);}to=(r,c.min(n-2));},_=>to=(r,c)}
                let v=data[to.0][to.1].clone();*at=to;SetWindowTextW(*edit,wide(&v).as_ptr());}self.go(h,to.0,to.1);}}
        InvalidateRect(h,null(),0);if self.done.is_some(){PostMessageW(h,WM_NULL,0,0);}
    }}
    /// Cells copied from a spreadsheet, placed from the current cell on.
    unsafe fn paste(&mut self,h:HWND,t:&str){unsafe{
        let mut to=(0,0);if let Body::Sheet{data,at,edit,..}=&mut self.body{for (i,line) in t.trim_end_matches(['\r','\n']).split('\n').take(500).enumerate(){for (j,v) in line.trim_end_matches('\r').split('\t').take(26).enumerate(){let (r,c)=(at.0+i,at.1+j);if r>=500||c>=26{continue;}while data.len()<=r{let n=data[0].len();data.push(vec![String::new();n]);}while data[0].len()<=c{for v in data.iter_mut(){v.push(String::new());}}data[r][c]=v.trim().to_owned();}}to=*at;let v=data[to.0][to.1].clone();SetWindowTextW(*edit,wide(&v).as_ptr());}self.go(h,to.0,to.1);
    }}
}
unsafe extern "system" fn field_proc(e:HWND,msg:u32,wp:WPARAM,lp:LPARAM,_:usize,kind:usize)->LRESULT{unsafe{
    let h=GetParent(e);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Form;if p.is_null(){return DefSubclassProc(e,msg,wp,lp);}
    if msg==WM_KEYDOWN{let f=&mut *p;let shift=GetKeyState(VK_SHIFT as i32)<0;match wp as u16{
        VK_ESCAPE=>{f.act(h,Hit::Cancel);return 0;},VK_RETURN if kind!=1||GetKeyState(VK_CONTROL as i32)<0=>{if let Body::Sheet{at,..}=&f.body{let a=*at;f.go(h,a.0+1,a.1);}else{f.act(h,Hit::Ok);}return 0;},
        VK_TAB=>{match &f.body{Body::Sheet{at,data,..}=>{let (a,n)=(*at,data[0].len());if shift{f.go(h,a.0,a.1.saturating_sub(1));}else if a.1+1>=n&&a.0+1<data.len(){f.go(h,a.0+1,0);}else{f.go(h,a.0,a.1+1);}},Body::Values{edits,..}=>{let i=edits.iter().position(|v|*v==e).unwrap_or(0);let n=edits.len();let to=edits[if shift{(i+n-1)%n}else{(i+1)%n}];SetFocus(to);send(to,0xb1,0,-1);}}return 0;},
        VK_UP|VK_DOWN if kind==2=>{if let Body::Sheet{at,..}=&f.body{let a=*at;f.go(h,if wp as u16==VK_UP{a.0.saturating_sub(1)}else{a.0+1},a.1);}return 0;},_=>{}}}
    if msg==WM_CHAR&&(wp==9||wp==27||wp==13&&kind!=1||wp==10){return 0;}
    if msg==WM_PASTE&&kind==2&&let Some(t)=extras::clipboard_text(h)&&t.trim_end().contains(['\t','\n']){(*p).paste(h,&t);return 0;}
    if msg==WM_MOUSEWHEEL&&kind==2{let f=&mut *p;if let Body::Sheet{at,..}=&f.body{let a=*at;f.go(h,if (wp>>16) as i16>0{a.0.saturating_sub(1)}else{a.0+1},a.1);}return 0;}
    DefSubclassProc(e,msg,wp,lp)
}}
unsafe extern "system" fn form_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
    if msg==WM_NCCREATE{let cs=&*(lp as *const CREATESTRUCTW);SetWindowLongPtrW(h,GWLP_USERDATA,cs.lpCreateParams as isize);return DefWindowProcW(h,msg,wp,lp);}
    let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut Form;if p.is_null(){return DefWindowProcW(h,msg,wp,lp);}let find=|f:&Form|{let (x,y)=(lp as i16 as i32,(lp>>16) as i16 as i32);f.hits.iter().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|v|v.1)};
    match msg{
        WM_ERASEBKGND=>1,WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(h,&mut ps);let mut r:RECT=std::mem::zeroed();GetClientRect(h,&mut r);let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,r.right,r.bottom);let old=SelectObject(mem,bmp);(*p).draw(&Canvas{dc:mem,dpi:GetDpiForWindow(h).max(96) as i32});BitBlt(dc,0,0,r.right,r.bottom,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);EndPaint(h,&ps);0},
        WM_MOUSEMOVE=>{let f=&mut *p;let hit=find(f);if hit!=f.hover{f.hover=hit;InvalidateRect(h,null(),0);}0},WM_LBUTTONUP=>{let f=&mut *p;if let Some(hit)=find(f){f.act(h,hit);}0},
        WM_NCHITTEST=>{let mut q=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(h,&mut q);if q.y<40*GetDpiForWindow(h).max(96) as i32/96{HTCAPTION as isize}else{HTCLIENT as isize}},
        WM_CTLCOLOREDIT=>{let t=theme((*p).dark);let dc=wp as HDC;SetTextColor(dc,rgb(t.ink));SetBkColor(dc,rgb(t.ribbon));SetDCBrushColor(dc,rgb(t.ribbon));GetStockObject(DC_BRUSH) as isize},
        WM_KEYDOWN=>{match wp as u16{VK_ESCAPE=>(*p).act(h,Hit::Cancel),VK_RETURN=>(*p).act(h,Hit::Ok),_=>{}}0},WM_CLOSE=>{(*p).act(h,Hit::Cancel);0},_=>DefWindowProcW(h,msg,wp,lp)}
}}
unsafe fn run(owner:HWND,mut f:Form)->Option<Form>{unsafe{
    let class=wide("RustOfficeForm");let instance=GetModuleHandleW(null());let wc=WNDCLASSW{style:CS_DROPSHADOW,lpfnWndProc:Some(form_proc),hInstance:instance,hCursor:LoadCursorW(null_mut(),IDC_ARROW),lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);
    let dpi=GetDpiForWindow(owner).max(96) as i32;let p=|v:i32|v*dpi/96;let mut r:RECT=std::mem::zeroed();GetWindowRect(owner,&mut r);let (x,y)=((r.left+r.right-p(f.w))/2,(r.top+r.bottom-p(f.h))/2);
    let mut starts=vec![];if let Body::Values{rows,..}=&mut f.body{starts=rows.iter_mut().map(|r|(r.1,std::mem::take(&mut r.0),r.2)).collect();for (r,s) in rows.iter_mut().zip(starts.iter()){r.0=s.1.split('\u{1}').next().unwrap_or("").into();}}
    f.font=cached_font(13*dpi/96,400);let title=wide(&f.title);let h=CreateWindowExW(WS_EX_TOOLWINDOW,class.as_ptr(),title.as_ptr(),WS_POPUP|WS_CLIPCHILDREN,x.max(0),y.max(0),p(f.w),p(f.h),owner,null_mut(),instance,&mut f as *mut _ as *mut c_void);if h.is_null(){return None;}
    let field=|text:&str,kind:u8,x:i32,y:i32,w:i32,hh:i32|{let e=CreateWindowExW(0,wide("EDIT").as_ptr(),wide(&text.replace("\r\n","\n").replace('\n',"\r\n")).as_ptr(),WS_CHILD|WS_VISIBLE|WS_TABSTOP|if kind==1{(ES_MULTILINE|ES_AUTOVSCROLL|ES_WANTRETURN) as u32|WS_VSCROLL}else{ES_AUTOHSCROLL as u32},p(x),p(y),p(w),p(hh),h,null_mut(),instance,null());send(e,WM_SETFONT,f.font as usize,1);send(e,0x00c5,8000,0);SetWindowSubclass(e,Some(field_proc),1,kind as usize);e};
    let first=match &mut f.body{Body::Values{edits,..}=>{let mut y=50;for (kind,text,hh) in &starts{if *kind<2{edits.push(field(text.split('\u{1}').nth(1).unwrap_or(""),*kind,LABEL+26,y+6,f.w-LABEL-52,hh-24));}y+=hh;}edits.first().copied()},Body::Sheet{data,edit,..}=>{*edit=field(&data[0][0].clone(),2,0,0,10,10);Some(*edit)}};
    if let Body::Sheet{data,..}=&f.body{let c=data[0].len().min(2)-1;let r=data.len().min(2)-1;f.go(h,r,c);}
    ShowWindow(h,SW_SHOW);if let Some(e)=first{SetFocus(e);send(e,0xb1,0,-1);}else{SetFocus(h);}EnableWindow(frame::root(owner),0);let mut m:MSG=std::mem::zeroed();while f.done.is_none(){let r=GetMessageW(&mut m,null_mut(),0,0);if r<=0{if r==0{PostQuitMessage(m.wParam as i32);}break;}TranslateMessage(&m);DispatchMessageW(&m);}
    let mut texts=vec![];if let Body::Values{edits,..}=&f.body{texts=edits.iter().map(|e|read(*e).replace("\r\n","\n")).collect();}EnableWindow(frame::root(owner),1);SetWindowLongPtrW(h,GWLP_USERDATA,0);DestroyWindow(h);SetForegroundWindow(frame::root(owner));
    if let Body::Values{rows,..}=&mut f.body{let mut t=texts.into_iter();for r in rows.iter_mut().filter(|r|r.1<2){r.0=t.next().unwrap_or_default();}}(f.done==Some(true)).then_some(f)
}}
fn dark(h:HWND)->bool{unsafe{let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *const State;!p.is_null()&&(*p).dark}}
/// Ask for values. Check boxes come back as "1" or "".
#[cfg(test)]thread_local!{/// What tests write into the fields; `None` keeps what a field shows.
    pub(super) static WORDS:std::cell::RefCell<Option<std::collections::VecDeque<Vec<Option<String>>>>>=const{std::cell::RefCell::new(None)};}
pub(super) unsafe fn ask(owner:HWND,title:&str,note:&str,fields:&[Field])->Option<Vec<String>>{unsafe{
    #[cfg(test)]if WORDS.with(|w|w.borrow().is_some()){let mut v=WORDS.with(|w|w.borrow_mut().as_mut().unwrap().pop_front())?;v.resize(fields.len(),None);return Some(fields.iter().zip(v).map(|(f,v)|v.unwrap_or_else(||match f{Field::Line(_,t)|Field::Area(_,t)=>t.clone(),Field::Check(_,on)=>if *on{"1".into()}else{String::new()}})).collect());}
    let mut rows=vec![];let mut checks=vec![];for f in fields{rows.push(match f{Field::Line(l,v)=>(format!("{l}\u{1}{v}"),0,ROW),Field::Area(l,v)=>(format!("{l}\u{1}{v}"),1,TALL),Field::Check(l,on)=>{checks.push(*on);(l.to_string(),2,34)}});}
    let help=note.split('\n').count() as i32;let h=50+rows.iter().map(|r|r.2).sum::<i32>()+56+if help>1{help*18+6}else{0};let f=run(owner,Form{title:title.into(),note:note.into(),dark:dark(owner),w:480,h,body:Body::Values{rows,edits:vec![],checks},hits:vec![],hover:None,done:None,font:null_mut()})?;
    let Body::Values{rows,checks,..}=f.body else{return None};let mut k=checks.into_iter();Some(rows.into_iter().map(|r|if r.1==2{if k.next()==Some(true){"1".into()}else{String::new()}}else{r.0}).collect())
}}
pub(super) unsafe fn sheet(owner:HWND,title:&str,data:Vec<Vec<String>>)->Option<Vec<Vec<String>>>{unsafe{
    let f=run(owner,Form{title:title.into(),note:"Names in the first column and row. Cells copied from a spreadsheet can be pasted.".into(),dark:dark(owner),w:36+HEAD+COLS as i32*CELL_W,h:48+(ROWS as i32+1)*CELL_H+10+30+60,body:Body::Sheet{data,at:(0,0),top:(0,0),edit:null_mut()},hits:vec![],hover:None,done:None,font:null_mut()})?;let Body::Sheet{data,..}=f.body else{return None};Some(data)
}}
