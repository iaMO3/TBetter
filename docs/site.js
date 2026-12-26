const one = s => document.querySelector(s);
const all = s => Array.from(document.querySelectorAll(s));
const film = one('dialog'), video = one('video');
one('.watch').onclick = () => {film.showModal(); video.play().catch(()=>{});};
one('.close').onclick = () => film.close();
film.onclick = e => {if(e.target === film)film.close();};
film.onclose = () => video.pause();
const captions = {
  start:'Open a pinned app or pick up a recent file.',
  search:'Type to search your apps, files and settings.',
  quick:'Change volume or brightness without leaving the desktop.',
  wifi:'Find a network from the quick settings panel.'
};
const tabs=all('.selector button');
tabs.forEach(tab => tab.onclick = () => {
  tabs.forEach(b=>b.setAttribute('aria-pressed',b===tab));
  const key=tab.dataset.page, img=one('#panel');
  img.src='assets/'+key+'.png';
  img.alt=one('#caption').textContent=captions[key];
});
const opacity=one('#opacity'),radius=one('#radius'),lab=one('.sample');
function update(){
  lab.style.setProperty('--alpha',opacity.value/100);
  lab.style.setProperty('--rad',radius.value+'px');
  one('#opacityVal').value=opacity.value+'%';
  one('#radiusVal').value=radius.value+' px';
}
opacity.oninput=radius.oninput=update;
const colors=all('.swatches button[aria-label]');
colors.forEach((item,index)=>item.onclick=()=>{
  colors.forEach(b=>b.setAttribute('aria-pressed',b===item));
  one('.wall').style.filter='hue-rotate('+[0,100,270][index]+'deg)';
});
one('#reset').onclick=()=>{opacity.value=82;radius.value=10;colors[0].click();update();};
update();
