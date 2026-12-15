const buttons = document.querySelectorAll("[data-view]");
const views = document.querySelectorAll(".content");
const title = document.querySelector("#page-title");

buttons.forEach((button) => {
  button.addEventListener("click", () => {
    const selected = button.dataset.view;
    buttons.forEach((item) => {
      const active = item === button;
      item.classList.toggle("active", active);
      if (active) item.setAttribute("aria-current", "page");
      else item.removeAttribute("aria-current");
    });
    views.forEach((view) => view.classList.toggle("hidden", view.id !== `view-${selected}`));
    title.textContent = selected.charAt(0).toUpperCase() + selected.slice(1);
  });
});
