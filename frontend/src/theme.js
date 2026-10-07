/** Runs the theme's own jQuery behaviors over the freshly rendered markup. */
export function themeEnhance() {
  const $ = window.jQuery;
  if (!$) return;
  const $root = $('#root');

  // deferred images + backgrounds (vanilla-lazyload mirror)
  $root.find('img[data-src]').each(function () {
    const $img = $(this);
    $img.attr('src', $img.attr('data-src'));
    $img.on('load', function () { $img.addClass('loaded'); });
    $img.attr('data-src', null);
  });
  $root.find('[data-bg]').each(function () {
    const $el = $(this);
    $el.css('background-image', `url(${$el.attr('data-bg')})`);
    $el.attr('data-bg', null);
  });

  // slick sliders (re-init if already initialized)
  const slickConfigs = {
    '.work-slide': {
      slidesToShow: 4, speed: 2000,
      responsive: [
        { breakpoint: 1200, settings: { slidesToShow: 3 } },
        { breakpoint: 768, settings: { slidesToShow: 2 } },
        { breakpoint: 480, settings: { slidesToShow: 1 } },
      ],
    },
    '.user-slide': {
      slidesToShow: 3,
      responsive: [
        { breakpoint: 1200, settings: { slidesToShow: 2 } },
        { breakpoint: 768, settings: { slidesToShow: 1 } },
        { breakpoint: 480, settings: { slidesToShow: 1 } },
      ],
    },
    '.testimonial-slide': {
      slidesToShow: 3, speed: 2000,
      responsive: [
        { breakpoint: 1200, settings: { slidesToShow: 2 } },
        { breakpoint: 768, settings: { slidesToShow: 1 } },
        { breakpoint: 480, settings: { slidesToShow: 1 } },
      ],
    },
    '.sponsor-slide': {
      slidesToShow: 4, speed: 2000,
      responsive: [
        { breakpoint: 1200, settings: { slidesToShow: 3 } },
        { breakpoint: 768, settings: { slidesToShow: 2 } },
        { breakpoint: 480, settings: { slidesToShow: 1 } },
      ],
    },
  };
  $.each(slickConfigs, (selector, extra) => {
    $root.find(selector).each(function () {
      const $el = $(this);
      if ($el.hasClass('slick-initialized')) $el.slick('unslick');
      $el.slick({
        dots: false, arrows: false, infinite: true, autoplay: true,
        slidesToScroll: 1, rtl: window.rtl === 1, ...extra,
      });
    });
  });

  // selects keep their niceSelect skin
  $root.find('select').each(function () {
    const $el = $(this);
    if (!$el.next().hasClass('nice-select')) $el.niceSelect();
  });

  // wow.js entrance animations, scoped to the new subtree
  if (window.WOW) {
    new window.WOW({ live: false }).init();
  }
}
