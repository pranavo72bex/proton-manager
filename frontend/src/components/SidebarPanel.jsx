import React from 'react';
import logo from '../assets/images/logo.png';
import "../components/component.css";


function Sidebar({ selected, onSelect }) {
  return (
    <div className='flex flex-col'>
      <div className='flex items-center mb-6"'>
        <img src={logo} alt="Logo" className='m-[20px] w-[40px] h-[40px]' />
        <h1 className='text-[1.4rem] text-[#c7d5e0] font-bold drop-shadow'>Proton</h1>
      </div>

      <ul className='flex flex-col items-start gap-2'>
        <li className={selected === 'Overview' ? "sidebar-option selected" : "sidebar-option"}
          onClick={() => onSelect('Overview')}
        >
          Overview
        </li>
        <li className={selected === 'Installed' ? "sidebar-option selected" : "sidebar-option"}
          onClick={() => onSelect('Installed')}
        >
          Installed
        </li>
      </ul>

    </div>
  )
}

export default Sidebar;