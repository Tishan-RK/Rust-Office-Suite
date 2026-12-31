//! Minimal binding to the Rich Edit Text Object Model. Reading formatting through
//! ranges neither moves the selection nor forces layout, unlike EM_EXSETSEL with
//! EM_GETCHARFORMAT, which costs milliseconds per query in long documents.
use std::{ffi::c_void,ptr::null_mut};
use windows_sys::{core::GUID,Win32::Foundation::HWND,Win32::UI::WindowsAndMessaging::{SendMessageW,WM_USER}};
const ITEXTDOCUMENT:GUID=GUID::from_u128(0x8cc497c0_a1df_11ce_8098_00aa0047be5d);
const UNDEFINED:i32=-9999999;const AUTO_COLOR:i32=-9999997;const CHAR_FORMAT:i32=13;
struct Com(*mut c_void);
impl Com{
    /// Address of a vtable slot. Slot numbers follow the declarations in tom.h.
    unsafe fn slot(&self,i:usize)->*const c_void{unsafe{*(*(self.0 as *const *const *const c_void)).add(i)}}
    unsafe fn out<T:Default>(&self,i:usize)->Option<T>{unsafe{let f:unsafe extern "system" fn(*mut c_void,*mut T)->i32=std::mem::transmute(self.slot(i));let mut v=T::default();(f(self.0,&mut v)>=0).then_some(v)}}
    unsafe fn object(&self,i:usize)->Option<Com>{unsafe{let f:unsafe extern "system" fn(*mut c_void,*mut *mut c_void)->i32=std::mem::transmute(self.slot(i));let mut p=null_mut();(f(self.0,&mut p)>=0&&!p.is_null()).then_some(Com(p))}}
    unsafe fn int(&self,i:usize)->Option<i32>{unsafe{self.out::<i32>(i).filter(|v|*v!=UNDEFINED)}}
    unsafe fn twips(&self,i:usize)->Option<i32>{unsafe{self.out::<f32>(i).filter(|v|*v>-9_000_000.0).map(|v|(v*20.0).round() as i32)}}
}
impl Drop for Com{fn drop(&mut self){unsafe{let f:unsafe extern "system" fn(*mut c_void)->u32=std::mem::transmute(self.slot(2));f(self.0);}}}
#[link(name="oleaut32")]unsafe extern "system"{fn SysFreeString(s:*mut u16);fn SysStringLen(s:*const u16)->u32;}

pub struct Chars{pub end:usize,pub bold:bool,pub italic:bool,pub underline:bool,pub strike:bool,pub script:i8,pub half_points:i32,pub color:Option<u32>,pub background:Option<u32>,pub face:String}
/// Twips, with alignment and line rule in PARAFORMAT2 numbering.
pub struct Para{pub align:i32,pub before:i32,pub after:i32,pub rule:i32,pub line:i32,pub left:i32,pub right:i32,pub first:i32,pub list:i32,pub style:i32,pub page_break:bool,pub keep:u16}
pub struct Reader{range:Com,_document:Com}
impl Reader{
    pub unsafe fn new(h:HWND)->Option<Self>{unsafe{
        let mut p:*mut c_void=null_mut();SendMessageW(h,WM_USER+60,0,&mut p as *mut _ as isize);if p.is_null(){return None;}let ole=Com(p);
        let query:unsafe extern "system" fn(*mut c_void,*const GUID,*mut *mut c_void)->i32=std::mem::transmute(ole.slot(0));let mut d=null_mut();if query(ole.0,&ITEXTDOCUMENT,&mut d)<0||d.is_null(){return None;}
        let document=Com(d);let range:unsafe extern "system" fn(*mut c_void,i32,i32,*mut *mut c_void)->i32=std::mem::transmute(document.slot(24));let mut r=null_mut();
        if range(document.0,0,0,&mut r)<0||r.is_null(){return None;}Some(Self{range:Com(r),_document:document})
    }}
    unsafe fn at(&self,start:usize,end:usize)->Option<()>{unsafe{let f:unsafe extern "system" fn(*mut c_void,i32,i32)->i32=std::mem::transmute(self.range.slot(28));(f(self.range.0,start as i32,end as i32)>=0).then_some(())}}
    /// Formatting at `start` and how far it extends, at most to `limit`.
    pub unsafe fn chars(&self,start:usize,limit:usize)->Option<Chars>{unsafe{
        self.at(start,start)?;let extend:unsafe extern "system" fn(*mut c_void,i32,i32,*mut i32)->i32=std::mem::transmute(self.range.slot(37));
        let mut moved=0;extend(self.range.0,CHAR_FORMAT,1,&mut moved);let end=self.range.out::<i32>(16)?.max(start as i32+1).min(limit as i32) as usize;self.at(start,end)?;
        let f=self.range.object(18)?;let on=|i|f.int(i).map(|v|v!=0);let color=|i|f.int(i).map(|v|if v==AUTO_COLOR{None}else{Some(v as u32)});
        let name:unsafe extern "system" fn(*mut c_void,*mut *mut u16)->i32=std::mem::transmute(f.slot(36));let mut s:*mut u16=null_mut();if name(f.0,&mut s)<0||s.is_null(){return None;}
        let face=String::from_utf16_lossy(std::slice::from_raw_parts(s,SysStringLen(s) as usize));SysFreeString(s);
        Some(Chars{end,bold:on(20)?,italic:on(30)?,underline:on(58)?,strike:on(52)?,script:if on(56)?{1}else if on(54)?{-1}else{0},half_points:f.twips(46)?/10,color:color(24)?,background:color(18)?,face})
    }}
    /// 0 lower, 1 upper, 2 title, 4 sentence, 5 toggled.
    pub unsafe fn change_case(&self,start:i32,end:i32,kind:i32)->bool{unsafe{self.at(start as usize,end as usize).is_some_and(|_|{let f:unsafe extern "system" fn(*mut c_void,i32)->i32=std::mem::transmute(self.range.slot(53));f(self.range.0,kind)>=0})}}
    /// Whether the paragraph at a position starts a new page.
    pub unsafe fn page_break(&self,at:usize)->bool{unsafe{self.at(at,at).and_then(|_|self.range.object(20)).and_then(|p|p.int(38)).is_some_and(|v|v!=0)}}
    /// Select from `anchor` to `active`; the cursor ends up at `active`.
    pub unsafe fn select(&self,anchor:i32,active:i32)->Option<()>{unsafe{let s=self._document.object(8)?;let f:unsafe extern "system" fn(*mut c_void,i32,i32)->i32=std::mem::transmute(s.slot(28));(f(s.0,anchor,active)>=0).then_some(())}}
    /// Screen position of the base line at a character, also outside the window.
    pub unsafe fn baseline(&self,at:i32)->Option<(i32,i32)>{unsafe{self.at(at as usize,at as usize)?;let f:unsafe extern "system" fn(*mut c_void,i32,*mut i32,*mut i32)->i32=std::mem::transmute(self.range.slot(54));let (mut x,mut y)=(0,0);(f(self.range.0,32|24|512,&mut x,&mut y)==0).then_some((x,y))}}
    pub unsafe fn para(&self,at:usize)->Option<Para>{unsafe{
        self.at(at,at)?;let p=self.range.object(20)?;let rule=p.int(25)?;let line=p.out::<f32>(24)?;
        Some(Para{align:p.int(14)?+1,before:p.twips(46)?,after:p.twips(44)?,rule,line:(line*20.0).round() as i32,left:p.twips(23)?,right:p.twips(40)?,first:p.twips(18)?,list:p.int(34)?,style:p.int(12)?,page_break:p.int(38)?!=0,keep:if p.int(19)?!=0{2}else{0}|if p.int(21)?!=0{4}else{0}})
    }}
}
