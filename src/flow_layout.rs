//! Which page holds a position, and where pages sit when scrolling. Positions are
//! UTF-16 offsets as the text control counts them.
pub fn page_at<T>(pages:&[T],offset:i32,end:impl Fn(&T)->i32)->Option<usize>{
 if pages.is_empty()||offset<0||offset>end(pages.last()?){return None;}
 Some(pages.partition_point(|p|end(p)<=offset).min(pages.len()-1))
}
// Page canvas coordinates are independent of document offsets and direction.
pub const GAP:i32=24;
pub fn scroll_max(count:usize,height:i32,viewport:i32)->i32{
 if count==0{return 0;}let full=count as i64*(height.max(1) as i64+GAP as i64)-GAP as i64;
 (full-viewport.max(1) as i64).clamp(0,i32::MAX as i64) as i32
}
pub fn scroll_for_page(index:usize,height:i32)->i32{(index as i64*(height.max(1) as i64+GAP as i64)).min(i32::MAX as i64)as i32}
pub fn visible_pages(count:usize,height:i32,viewport:i32,scroll:i32)->std::ops::Range<usize>{
 let stride=height.max(1) as i64+GAP as i64;let lo=scroll.max(0) as i64;let hi=lo+viewport.max(1) as i64;
 ((lo/stride)as usize).min(count)..(((hi-1)/stride+1)as usize).min(count)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn pages_and_positions(){let p=[(0,3),(3,5),(5,8),(8,12)];for (at,want) in [(0,Some(0)),(3,Some(1)),(5,Some(2)),(12,Some(3)),(13,None),(-1,None)]{assert_eq!(page_at(&p,at,|p|p.1),want);}assert_eq!(page_at::<(i32,i32)>(&[],0,|p|p.1),None);}
 #[test]fn canvas_scroll_and_virtual_visibility(){
  assert_eq!(scroll_max(3,100,70),278);
  assert_eq!(scroll_for_page(1,100),124);
  assert_eq!(visible_pages(3,100,70,80),0..2);
  assert_eq!(visible_pages(3,100,70,248),2..3);
  assert_eq!(visible_pages(0,100,70,0),0..0);
 }
}

