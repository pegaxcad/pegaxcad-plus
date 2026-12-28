import { session } from "./oturum.mjs";
const V=[421000,4182000];
await session({ file: "yuzey/vadi.dxf", base:V, plain:true }, async (o)=>{ const {click,prompt,type,page,log}=o; await o.see(V[0]+200,V[1]+66,1500);
 await type("UCGEN"); await click(-5,30); await click(300,128); await type(""); await page.waitForTimeout(1200);
 await type("KUBAJ"); await type("100"); await type(""); 
 for (let i=0;i<8;i++){ await page.waitForTimeout(200); console.log(i, await page.locator("aside.result").count(), (await log()).at(-1)); }
 await page.screenshot({path: process.env.EKRAN+"/kubaj.png"});
 const b = await page.locator("aside.result").boundingBox().catch(()=>null); console.log(b);
});
