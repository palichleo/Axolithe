/** Ce qui défile dans son bloc (fondu.css) : en reste-t-il au-dessus, au-dessous de ce qui se voit ? `bas` : où finit son contenu. */
export function direCeQuiReste(zone, bas = zone.scrollHeight) {
  zone.toggleAttribute('data-avant', zone.scrollTop > 3);
  zone.toggleAttribute('data-apres', bas - zone.clientHeight - zone.scrollTop > 3);
}
