use super::*;
use std::result::Result::Ok;
use zeroize::Zeroizing;
struct Password{confirm:bool,value:Option<Zeroizing<String>>}
fn word(v:&mut Vec<u16>,x:u32){v.push(x as u16);v.push((x>>16)as u16);}
fn control(v:&mut Vec<u16>,style:u32,x:u16,y:u16,w:u16,h:u16,id:u16,class:u16,text:&str){
 if v.len()%2!=0{v.push(0);}word(v,style);word(v,0);v.extend([x,y,w,h,id,0xffff,class]);v.extend(wide(text));v.push(0);
}
fn template(confirm:bool)->Vec<u16>{
 let mut v=vec![];word(&mut v,WS_POPUP|WS_CAPTION|WS_SYSMENU|DS_MODALFRAME as u32);word(&mut v,0);
 v.extend([if confirm{6}else{4},0,0,252,if confirm{122}else{82},0,0]);v.extend(wide(if confirm{"Protect document"}else{"Unlock document"}));
 let base=WS_CHILD|WS_VISIBLE;control(&mut v,base,10,7,230,12,100,0x82,if confirm{"Enter a strong password (at least 12 characters)."}else{"Enter the password for this encrypted document."});
 control(&mut v,base|WS_BORDER|WS_TABSTOP|ES_PASSWORD as u32|ES_AUTOHSCROLL as u32,10,23,230,14,101,0x81,"");
 if confirm{control(&mut v,base,10,43,230,12,102,0x82,"Confirm password");control(&mut v,base|WS_BORDER|WS_TABSTOP|ES_PASSWORD as u32|ES_AUTOHSCROLL as u32,10,58,230,14,103,0x81,"");}
 let y=if confirm{96}else{56};control(&mut v,base|WS_TABSTOP|BS_DEFPUSHBUTTON as u32,125,y,55,15,IDOK as u16,0x80,"OK");control(&mut v,base|WS_TABSTOP,185,y,55,15,IDCANCEL as u16,0x80,"Cancel");v
}
unsafe extern "system" fn password_proc(hwnd:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->isize{unsafe{
 match msg{
 WM_INITDIALOG=>{SetWindowLongPtrW(hwnd,GWLP_USERDATA,lp);for id in [101,103]{let e=GetDlgItem(hwnd,id);if !e.is_null(){send(e,0xc5,256,0);}}SetFocus(GetDlgItem(hwnd,101));0},
 WM_COMMAND=>{let id=(wp&0xffff)as i32;if id==IDCANCEL{EndDialog(hwnd,0);return 1;}if id==IDOK{let p=GetWindowLongPtrW(hwnd,GWLP_USERDATA)as *mut Password;if p.is_null(){EndDialog(hwnd,0);return 1;}let read=|id|{let mut b=Zeroizing::new(vec![0u16;257]);let n=GetDlgItemTextW(hwnd,id,b.as_mut_ptr(),257).max(0)as usize;Zeroizing::new(String::from_utf16_lossy(&b[..n]))};let a=read(101);if a.is_empty()||((*p).confirm&&(a.chars().count()<12||*a!=*read(103))){MessageBoxW(hwnd,wide("Passwords must match and contain at least 12 characters.").as_ptr(),wide("Password").as_ptr(),MB_ICONWARNING);return 1;}SetDlgItemTextW(hwnd,101,wide("").as_ptr());if (*p).confirm{SetDlgItemTextW(hwnd,103,wide("").as_ptr());}(*p).value=Some(a);EndDialog(hwnd,1);return 1;}0},
 WM_CLOSE=>{EndDialog(hwnd,0);1},_=>0}
}}
pub(super) unsafe fn prompt(hwnd:HWND,confirm:bool)->Option<Zeroizing<String>>{unsafe{let mut p=Password{confirm,value:None};let t=template(confirm);let r=DialogBoxIndirectParamW(GetModuleHandleW(null()),t.as_ptr().cast(),hwnd,Some(password_proc),&mut p as *mut _ as isize);if r==1{p.value}else{None}}}
pub(super) unsafe fn pick(hwnd:HWND,save:bool,title:&str,extension:&str,filter:&str)->Option<PathBuf>{unsafe{
 let mut buf=vec![0u16;32768];if save{let b=wide(title);buf[..b.len()].copy_from_slice(&b);}
 let filter:Vec<u16>=filter.encode_utf16().collect();let def=wide(extension);let mut o:OPENFILENAMEW=std::mem::zeroed();o.lStructSize=std::mem::size_of::<OPENFILENAMEW>()as u32;o.hwndOwner=hwnd;o.lpstrFile=buf.as_mut_ptr();o.nMaxFile=buf.len()as u32;o.lpstrDefExt=def.as_ptr();o.lpstrFilter=filter.as_ptr();o.nFilterIndex=1;o.Flags=OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR|OFN_EXPLORER|if save{OFN_OVERWRITEPROMPT}else{OFN_FILEMUSTEXIST};if (if save{GetSaveFileNameW(&mut o)}else{GetOpenFileNameW(&mut o)})==0{return None;}use std::os::windows::ffi::OsStringExt;Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|v|*v==0).unwrap_or(buf.len())])))
}}
pub(super) unsafe fn protect(hwnd:HWND,s:&mut State)->io::Result<bool>{unsafe{
 if s.deck.is_some()||s.book.is_some(){return Err(io::Error::other("Password protection is for documents only at the moment."));}
 let Some(path)=pick(hwnd,true,"Protected.rosx","rosx","Encrypted Rust Office document (*.rosx)\0*.rosx\0\0")else{return Ok(false)};
 if ext(&path)!="rosx"||s.protected.as_ref().is_some_and(|p|same_path(p,&path)){return Err(io::Error::other("Choose a new .rosx filename, not the imported original."));}
 let Some(pass)=prompt(hwnd,true)else{return Ok(false)};let (data,document)=docx_output(s)?;let data=Zeroizing::new(data);let encrypted=crate::secure::encrypt(&data,pass.as_bytes())?;docx::atomic_write(&path,&encrypted)?;
 clear_snapshot(s);s.origin=docx::preserve::Origin::new(data.to_vec(),document).ok();s.path=Some(path.clone());s.protected=None;s.encrypted=true;s.dirty=false;send(s.edit,EM_SETMODIFY,0,0);record(s.owner,&path);s.status="Encrypted document saved. Plaintext recovery disabled.".into();Ok(true)
}}
pub(super) unsafe fn unlock(hwnd:HWND,path:&Path)->io::Result<Option<Vec<u8>>>{unsafe{
 if fs::metadata(path)?.len()>crate::secure::MAX as u64+52{return Err(io::Error::other("Encrypted document exceeds limit."));}
 let Some(pass)=prompt(hwnd,false)else{return Ok(None)};let data=fs::read(path)?;let plain=crate::secure::decrypt(&data,pass.as_bytes())?;Ok(Some(plain.to_vec()))
}}
