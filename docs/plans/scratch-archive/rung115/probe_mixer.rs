use turbojet::gas::*; use turbojet::components::*;
pub struct Mx{pub gas:Gas,pub s6a:FlowState,pub frozen:FlowState,pub m16:f64,pub m6a:f64,pub ar:f64,pub p6:f64,pub pi:f64}
fn root(lo:f64,hi:f64,mut r:impl FnMut(f64)->f64)->f64{let(mut a,mut b)=(lo,hi);let(mut fa,mut fb)=(r(a),r(b));
 for _ in 0..200{let c=(a*fb-b*fa)/(fb-fa);let fc=r(c);if fc==0.0{return c}if fc*fb<0.0{a=b;fa=fb}else{fa*=0.5}b=c;fb=fc;if (b-a).abs()<=1e-14*b.abs(){break}}b}
pub fn blend(g:&Gas,ma:f64,mb:f64)->Gas{ // ma hot, mb cold
 let s=&g.spec; let m=ma+mb; let(ya,yb)=(ma/m,mb/m); let r=ya*s.r_t+yb*s.r_c;
 if g.is_equilibrium()||s.reacting_hot{return g.clone()}
 let mut n=s.clone(); n.r_t=r;
 match(&s.cp_c_coeffs,&s.cp_t_coeffs){(Some(c),Some(t))=>{let f=|c:&[f64;5],t:&[f64;5]|{let mut o=[0.0;5];for i in 0..5{o[i]=(ya*s.r_t*t[i]+yb*s.r_c*c[i])/r}o};n.cp_t_coeffs=Some((f(&c.0,&t.0),f(&c.1,&t.1)));}
 _=>{let cp=ya*s.cp_t+yb*s.cp_c;let gg=(ya*s.cp_t*g.g_t()+yb*s.cp_c*g.g_c())/cp;n.cp_t=cp;n.gamma_t=1.0/(1.0-gg);}}
 Gas::new(n)}
/// s5 hot, s16 cold
pub fn mix(g:&Gas,s4:&FlowState,s5:&FlowState,s16:&FlowState,m6:f64,pf:f64)->Result<Mx,String>{
 let g=g.clone(); let comp=if g.is_equilibrium(){Some(g.try_freeze_equilibrium(s4.far,s4.tt,s4.pt).map_err(|e|e.0)?)}else{None};
 let f=s5.far; let r=g.r_t_at(f); let h5=g.h_t(s5.tt,f);
 let t6=root(0.5*s5.tt,s5.tt,|t|(h5-g.h_t(t,f))-0.5*m6*m6*g.gamma_t_at(t,f)*r*t);
 let v6=(2.0*(h5-g.h_t(t6,f))).sqrt(); let p6=s5.pt*g.pr_t(t6,f)/g.pr_t(s5.tt,f);
 if s16.pt<=p6{return Err("bypass cannot enter".into())}
 if p6/s16.pt<0.5{return Err("bypass supersonic".into())}
 let t16=g.t_from_pr_c(g.pr_c(s16.tt)*(p6/s16.pt)); let v16=(2.0*(g.h_c(s16.tt)-g.h_c(t16))).sqrt();
 let m16=v16/(g.gamma_c_at(t16)*g.r_c()*t16).sqrt(); if m16>=1.0{return Err("bypass supersonic".into())}
 let a6=s5.mdot*r*t6/(p6*v6); let a16=s16.mdot*g.r_c()*t16/(p6*v16);
 let m=s5.mdot+s16.mdot; let air=s5.mdot/(1.0+f); let fm=(s5.mdot-air)/(air+s16.mdot);
 let e=(s5.mdot*h5+s16.mdot*g.h_c(s16.tt))/m; let gm=blend(&g,s5.mdot,s16.mdot);
 let ttm; let mut frozen=FlowState{tt:0.0,pt:s5.pt,mdot:m,far:fm};
 if let Some(c)=comp{
  let hin=(air*g.h_products_abs_b(&c,s5.tt)+s16.mdot*g.h_air_abs_b(s16.tt))/(air+s16.mdot);
  let mut err=None; let mut res=|t:f64|match g.try_equilibrium_composition(fm,t,s5.pt){Ok(q)=>hin-g.h_products_abs_b(&q,t),Err(e)=>{err=Some(e.0);f64::NAN}};
  let guess=g.t_from_h_t(e,f); let(lo,hi)=(guess-60.0,guess+120.0); ttm=root(lo,hi,&mut res);
  if let Some(e)=err{return Err(format!("EQ {e} at T~{guess:.0} far {fm:.5}"))}
  if !ttm.is_finite(){return Err(format!("EQ nan at {guess}"))}
  frozen.tt=ttm; gm.try_freeze_equilibrium(s4.far,s4.tt,s4.pt).map_err(|e|e.0)?; gm.try_freeze_equilibrium(fm,ttm,s5.pt).map_err(|e|format!("{} f",e.0))?;
 }else{ttm=gm.t_from_h_t(e,fm);frozen.tt=ttm}
 let gg=m/(a6+a16); let imp=p6+(s5.mdot*v6+s16.mdot*v16)/(a6+a16);
 let rm=gm.r_t_at(fm); let ht=gm.h_t(ttm,fm); let temp=|u:f64|gm.t_from_h_t(ht-u,fm);
 let ts=root(0.5*ttm,ttm,|t|(ht-gm.h_t(t,fm))-0.5*gm.gamma_t_at(t,fm)*rm*t); let vs=(2.0*(ht-gm.h_t(ts,fm))).sqrt();
 let q=|v:f64|gg*rm*temp(0.5*v*v)+gg*v*v-imp*v; if q(vs)>0.0{return Err("mixer chokes".into())}
 let v=root(0.0,vs,q); let t=temp(0.5*v*v); let p=gg/v*rm*t; let pt=p*gm.pr_t(ttm,fm)/gm.pr_t(t,fm);
 let m6a=v/(gm.gamma_t_at(t,fm)*rm*t).sqrt();
 Ok(Mx{s6a:FlowState{tt:ttm,pt:pt*pf,mdot:m,far:fm},frozen,m16,m6a,ar:a16/a6,p6,pi:pt/s5.pt,gas:gm})}
