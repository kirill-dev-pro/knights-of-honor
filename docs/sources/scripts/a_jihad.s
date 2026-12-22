module a_jihad;


CArmy *wait_for_completion(long hArmy)
{
  CArmy   *pArmy;
  
  do {
    this->Sleep(1000);
    
    //Getting the army
    pArmy = HMO(hArmy); 
     
  }while(pArmy && pArmy->ValidateJihadTarget());
  return pArmy;
};

void main(long hArmy, long hTarget)
{
  CArmy       *pArmy;
  
  pArmy = HMO(hArmy);
  if (!pArmy)
    return;

  //Start action
  pArmy->ExecuteAction(AC_FIGHT, hTarget);
  
  pArmy = wait_for_completion(hArmy);
  if (!pArmy) 
    return;
  
  //Dissappear!
  DestroyMapObj(pArmy);
  return;
};