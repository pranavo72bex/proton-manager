import React from 'react';
import logo from '../assets/images/logo.png';
import { useTranslation } from 'react-i18next';


function Sidebar({ selected, onSelect }) {

  const { t } = useTranslation();

  const menu = [
    { label: t("sidebar_overview"), value: "Overview" },
    { label: t("sidebar_installed"), value: "Installed" },
  ];

  return (
    <div className="flex flex-col items-start min-h-screen bg-[#111922] py-[8px] px-[8px]">
      <div className="flex items-center mb-8">
        <img src={logo} alt="Logo" className="m-[5px] w-[40px] h-[40px]" />
        <h1
          className="text-[1.4rem] text-[#c7d5e0] font-bold"
          style={{ textShadow: "1px 1px 4px #00000055" }}
        >
          Proton
        </h1>
      </div>
      <ul className="flex flex-col gap-2 w-full max-w-[180px]">
        {menu.map((item) => (
          <li
            key={item.value}
            className={`m-[5px] px-[4px] py-[2py] cursor-pointer font-medium transition-colors duration-200
              ${selected === item.value
                ? "text-[#66c0f4]"
                : "text-[#c7d5e0]"
              }
            `}
            onClick={() => onSelect(item.value)}
            tabIndex={0}
            onKeyDown={e => (e.key === "Enter" || e.key === " ") && onSelect(item.value)}
          >
            {item.label}
          </li>
        ))}
      </ul>
    </div>
  );
}

export default Sidebar;