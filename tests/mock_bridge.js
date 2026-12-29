// Headless Shell lacks MV3. Emulate message delivery only, use the real worker & compressed files.
let handler;
const chrome={runtime:{id:'test',getURL:path=>location.origin+'/__test__/'+path,
  onMessage:{addListener:cb=>handler=cb},
  sendMessage:msg=>new Promise((resolve,reject)=>{
    if(!handler(msg,{tab:{id:1},frameId:0,id:'test',url:location.href},resolve)) reject(new Error('invalid sender'));
  })}};
