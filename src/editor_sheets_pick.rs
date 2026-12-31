//! A list to search and choose from, with or without ticks: filters and functions.
use super::*;
pub(in crate::ui::editor) enum Answer{Action(usize),Row(usize),Ticks(Vec<bool>)}
#[derive(Clone,Copy,PartialEq,Debug)]enum Hit{Action(usize),Row(usize),All,Ok,Cancel}
struct List{title:String,dark:bool,w:i32,h:i32,actions:Vec<String>,/// Name, what stands beside it, and more about it below.
    rows:Vec<(String,String,String)>,ticks:Option<Vec<bool>>,shown:Vec<usize>,at:usize,top:usize,hits:Vec<(RECT,Hit)>,hover:Option<Hit>,done:Option<Option<Answer>>,edit:HWND}
const LINE:i32=26;const SEEN:usize=11;
impl List{
    fn body(&self)->i32{46+self.actions.len() as i32*28+if self.actions.is_empty(){0}else{8}}
    fn draw(&mut self,c:&Canvas){
        let t=theme(self.dark);c.box_fill(0,0,self.w,self.h,t.ribbon,0);c.outline(0,0,self.w,self.h,0,t.edge);c.text(14,6,self.w-28,30,&self.title,14,t.ink,600,DT_LEFT);let mut hits=vec![];let hot=|h:Hit|self.hover==Some(h);let mut y=42;
        for (i,a) in self.actions.iter().enumerate(){if hot(Hit::Action(i)){c.box_fill(6,y,self.w-12,28,t.hover,4);}c.text(14,y,self.w-28,28,a,12,t.ink,400,DT_LEFT);hits.push((c.rect(6,y,self.w-12,28),Hit::Action(i)));y+=28;}if !self.actions.is_empty(){c.box_fill(10,y+3,self.w-20,1,t.line,0);y+=8;}
        c.outline(12,y,self.w-24,30,4,t.edge);c.icon(self.w-40,y,28,30,0xE721,12,t.muted);y+=36;
        let tick=|x:i32,y:i32,on:bool|{c.box_fill(x,y,16,16,if on{t.accent}else{t.ribbon},3);c.outline(x,y,16,16,3,if on{t.accent}else{t.muted});if on{let k=if self.dark{0x101113}else{WHITE};c.line(x+3,y+8,x+7,y+12,k,2);c.line(x+7,y+12,x+13,y+5,k,2);}};
        if let Some(v)=&self.ticks{let all=self.shown.iter().all(|i|v[*i])&&!self.shown.is_empty();if hot(Hit::All){c.box_fill(6,y,self.w-12,LINE,t.hover,4);}tick(16,y+5,all);c.text(42,y,self.w-56,LINE,if self.shown.len()==self.rows.len(){"Everything"}else{"Everything found"},12,t.ink,600,DT_LEFT);hits.push((c.rect(6,y,self.w-12,LINE),Hit::All));y+=LINE;}
        for k in self.top..(self.top+SEEN).min(self.shown.len()){let i=self.shown[k];let (n,m,_)=&self.rows[i];if k==self.at&&self.ticks.is_none(){c.box_fill(6,y,self.w-12,LINE,t.on,4);}else if hot(Hit::Row(k)){c.box_fill(6,y,self.w-12,LINE,t.hover,4);}
            let x=if let Some(v)=&self.ticks{tick(16,y+5,v[i]);42}else{16};let w=if m.is_empty(){self.w-x-20}else{150};c.text(x,y,w,LINE,n,12,t.ink,if m.is_empty(){400}else{600},DT_LEFT|DT_END_ELLIPSIS);if !m.is_empty(){c.text(x+154,y,self.w-x-172,LINE,m,11,t.muted,400,DT_LEFT|DT_END_ELLIPSIS);}hits.push((c.rect(6,y,self.w-12,LINE),Hit::Row(k)));y+=LINE;}
        if self.shown.is_empty(){c.text(16,y,self.w-32,LINE,"Nothing found",12,t.muted,400,DT_LEFT);}
        if self.shown.len()>SEEN{let top=self.h-52-SEEN as i32*LINE-if self.ticks.is_none(){44}else{0};let all=SEEN as i32*LINE;let len=(all*SEEN as i32/self.shown.len() as i32).max(20);let to=top+(all-len)*self.top as i32/(self.shown.len()-SEEN).max(1) as i32;c.box_fill(self.w-7,to,4,len,t.muted,2);}
        if self.ticks.is_none()&&let Some(i)=self.shown.get(self.at){let y=self.h-92;c.box_fill(10,y-2,self.w-20,1,t.line,0);let v=wide(&self.rows[*i].2);unsafe{let old=SelectObject(c.dc,cached_font(c.s(12),400));SetBkMode(c.dc,TRANSPARENT as i32);SetTextColor(c.dc,rgb(t.muted));let mut r=c.rect(16,y+3,self.w-32,38);DrawTextW(c.dc,v.as_ptr(),-1,&mut r,DT_WORDBREAK|DT_NOPREFIX|DT_END_ELLIPSIS);SelectObject(c.dc,old);}}
        for (i,(n,h)) in [("OK",Hit::Ok),("Cancel",Hit::Cancel)].into_iter().enumerate(){let x=self.w-196+i as i32*94;let main=i==0;let fill=if main{t.accent}else{t.hover};c.box_fill(x,self.h-42,86,30,if hot(h){blend(fill,t.ink,12)}else{fill},4);c.text(x,self.h-42,86,30,n,12,if main{if self.dark{0x101113}else{WHITE}}else{t.ink},if main{600}else{400},DT_CENTER);hits.push((c.rect(x,self.h-42,86,30),h));}
        self.hits=hits;
    }
    unsafe fn search(&mut self){unsafe{let t=super::read(self.edit).trim().to_lowercase();let mut v:Vec<usize>=(0..self.rows.len()).filter(|i|{let r=&self.rows[*i];t.is_empty()||r.0.to_lowercase().contains(&t)||self.ticks.is_none()&&r.2.to_lowercase().contains(&t)}).collect();if self.ticks.is_none()&&!t.is_empty(){v.sort_by_key(|i|{let n=self.rows[*i].0.to_lowercase();if n.starts_with(&t){0}else if n.contains(&t){1}else{2}});}self.shown=v;self.at=0;self.top=0;}}
    fn go(&mut self,by:i32){let n=self.shown.len();if n==0{return;}self.at=(self.at as i32+by).clamp(0,n as i32-1) as usize;self.top=self.top.min(self.at).max((self.at+1).saturating_sub(SEEN));}
    fn act(&mut self,h:Hit,twice:bool){match h{Hit::Action(i)=>self.done=Some(Some(Answer::Action(i))),Hit::Cancel=>self.done=Some(None),Hit::Ok=>self.done=Some(match &self.ticks{Some(v)=>{// Searching and pressing OK keeps only what was found.
            let mut v=v.clone();if self.shown.len()<self.rows.len(){for (i,on) in v.iter_mut().enumerate(){*on&=self.shown.contains(&i);}}Some(Answer::Ticks(v))},None=>self.shown.get(self.at).map(|i|Answer::Row(*i))}),
        Hit::All=>if let Some(v)=&mut self.ticks{let on=!self.shown.iter().all(|i|v[*i]);for i in &self.shown{v[*i]=on;}},Hit::Row(k)=>{if let Some(i)=self.shown.get(k){if let Some(v)=&mut self.ticks{v[*i]=!v[*i];}self.at=k;}if twice&&self.ticks.is_none(){self.act(Hit::Ok,false);}}}}
}
unsafe extern "system" fn field(e:HWND,msg:u32,wp:WPARAM,lp:LPARAM,_:usize,_:usize)->LRESULT{unsafe{
    let h=GetParent(e);let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut List;if !p.is_null(){let l=&mut *p;if msg==WM_KEYDOWN{let hit=match wp as u16{VK_ESCAPE=>Some(Hit::Cancel),VK_RETURN=>Some(Hit::Ok),VK_DOWN=>{l.go(1);None}VK_UP=>{l.go(-1);None}VK_NEXT=>{l.go(10);None}VK_PRIOR=>{l.go(-10);None}_=>return DefSubclassProc(e,msg,wp,lp)};if let Some(k)=hit{l.act(k,false);PostMessageW(h,WM_NULL,0,0);}InvalidateRect(h,null(),0);return 0;}
        if msg==WM_CHAR&&matches!(wp,13|27|9){return 0;}if msg==WM_MOUSEWHEEL{SendMessageW(h,msg,wp,lp);return 0;}}DefSubclassProc(e,msg,wp,lp)
}}
unsafe extern "system" fn list_proc(h:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT{unsafe{
    if msg==WM_NCCREATE{let cs=&*(lp as *const CREATESTRUCTW);SetWindowLongPtrW(h,GWLP_USERDATA,cs.lpCreateParams as isize);return DefWindowProcW(h,msg,wp,lp);}let p=GetWindowLongPtrW(h,GWLP_USERDATA) as *mut List;if p.is_null(){return DefWindowProcW(h,msg,wp,lp);}let l=&mut *p;let find=|l:&List|{let (x,y)=(lp as i16 as i32,(lp>>16) as i16 as i32);l.hits.iter().find(|(r,_)|x>=r.left&&x<r.right&&y>=r.top&&y<r.bottom).map(|v|v.1)};
    match msg{
        WM_ERASEBKGND=>1,WM_PAINT=>{let mut ps:PAINTSTRUCT=std::mem::zeroed();let dc=BeginPaint(h,&mut ps);let mut r:RECT=std::mem::zeroed();GetClientRect(h,&mut r);let mem=CreateCompatibleDC(dc);let bmp=CreateCompatibleBitmap(dc,r.right,r.bottom);let old=SelectObject(mem,bmp);l.draw(&Canvas{dc:mem,dpi:GetDpiForWindow(h).max(96) as i32});BitBlt(dc,0,0,r.right,r.bottom,mem,0,0,SRCCOPY);SelectObject(mem,old);DeleteObject(bmp);DeleteDC(mem);EndPaint(h,&ps);0},
        WM_COMMAND=>{if (wp>>16)&0xffff==EN_CHANGE as usize&&!l.edit.is_null(){l.search();InvalidateRect(h,null(),0);}0},
        WM_MOUSEMOVE=>{let k=find(l);if k!=l.hover{l.hover=k;InvalidateRect(h,null(),0);}0},WM_LBUTTONUP|WM_LBUTTONDBLCLK=>{if let Some(k)=find(l){l.act(k,msg==WM_LBUTTONDBLCLK);InvalidateRect(h,null(),0);PostMessageW(h,WM_NULL,0,0);}0},
        WM_MOUSEWHEEL=>{let by=if (wp>>16) as i16>0{-3}else{3};let max=l.shown.len().saturating_sub(SEEN) as i32;l.top=(l.top as i32+by).clamp(0,max) as usize;InvalidateRect(h,null(),0);0},
        WM_NCHITTEST=>{let mut q=POINT{x:lp as i16 as i32,y:(lp>>16) as i16 as i32};ScreenToClient(h,&mut q);if q.y<38*GetDpiForWindow(h).max(96) as i32/96{HTCAPTION as isize}else{HTCLIENT as isize}},
        WM_ACTIVATE=>{if wp&0xffff==0&&l.done.is_none()&&lp as HWND!=null_mut()&&!l.actions.is_empty(){l.done=Some(None);PostMessageW(h,WM_NULL,0,0);}DefWindowProcW(h,msg,wp,lp)},
        WM_CTLCOLOREDIT=>{let t=theme(l.dark);let dc=wp as HDC;SetTextColor(dc,rgb(t.ink));SetBkColor(dc,rgb(t.ribbon));SetDCBrushColor(dc,rgb(t.ribbon));GetStockObject(DC_BRUSH) as isize},WM_CLOSE=>{l.done=Some(None);0},_=>DefWindowProcW(h,msg,wp,lp)}
}}
#[cfg(test)]thread_local!{/// What a test answers instead of a person.
    pub(super) static REPLY:std::cell::RefCell<Vec<Answer>>=const{std::cell::RefCell::new(vec![])};}
/// `at` is a place on the screen; without it the list stands in the middle.
pub(in crate::ui::editor) unsafe fn ask(owner:HWND,title:&str,actions:&[&str],rows:Vec<(String,String,String)>,ticks:Option<Vec<bool>>,at:Option<(i32,i32)>)->Option<Answer>{unsafe{
    #[cfg(test)]if let Some(a)=REPLY.with(|r|r.borrow_mut().pop()){return Some(a);}
    let s=&*tabs::state(owner);let shown=(0..rows.len()).collect();let plain=ticks.is_some();let mut l=List{title:title.into(),dark:s.dark,w:if plain{320}else{560},h:0,actions:actions.iter().map(|a|a.to_string()).collect(),rows,ticks,shown,at:0,top:0,hits:vec![],hover:None,done:None,edit:null_mut()};l.h=l.body()+36+if plain{LINE}else{44}+SEEN as i32*LINE+50;
    let class=wide("RustOfficeList");let instance=GetModuleHandleW(null());let wc=WNDCLASSW{style:CS_DROPSHADOW|CS_DBLCLKS,lpfnWndProc:Some(list_proc),hInstance:instance,hCursor:LoadCursorW(null_mut(),IDC_ARROW),lpszClassName:class.as_ptr(),..std::mem::zeroed()};RegisterClassW(&wc);
    let dpi=GetDpiForWindow(owner).max(96) as i32;let p=|v:i32|v*dpi/96;let mut r:RECT=std::mem::zeroed();GetWindowRect(owner,&mut r);let (mut x,mut y)=at.unwrap_or(((r.left+r.right-p(l.w))/2,(r.top+r.bottom-p(l.h))/2));let mut m:MONITORINFO=std::mem::zeroed();m.cbSize=std::mem::size_of::<MONITORINFO>() as u32;if GetMonitorInfoW(MonitorFromWindow(owner,MONITOR_DEFAULTTONEAREST),&mut m)!=0{x=x.min(m.rcWork.right-p(l.w)).max(m.rcWork.left);y=y.min(m.rcWork.bottom-p(l.h)).max(m.rcWork.top);}
    let h=CreateWindowExW(WS_EX_TOOLWINDOW,class.as_ptr(),wide(title).as_ptr(),WS_POPUP|WS_CLIPCHILDREN,x,y,p(l.w),p(l.h),owner,null_mut(),instance,&mut l as *mut _ as *mut c_void);if h.is_null(){return None;}
    let e=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_CHILD|WS_VISIBLE|ES_AUTOHSCROLL as u32,p(20),p(l.body()+4),p(l.w-66),p(20),h,null_mut(),instance,null());send(e,WM_SETFONT,cached_font(13*dpi/96,400) as usize,1);send(e,0x1501,1,wide("Search").as_ptr() as isize);SetWindowSubclass(e,Some(field),1,0);l.edit=e;
    ShowWindow(h,SW_SHOW);SetFocus(e);EnableWindow(frame::root(owner),0);let mut m:MSG=std::mem::zeroed();while l.done.is_none(){let r=GetMessageW(&mut m,null_mut(),0,0);if r<=0{if r==0{PostQuitMessage(m.wParam as i32);}break;}TranslateMessage(&m);DispatchMessageW(&m);}
    EnableWindow(frame::root(owner),1);SetWindowLongPtrW(h,GWLP_USERDATA,0);DestroyWindow(h);SetForegroundWindow(frame::root(owner));l.done.flatten()
}}
